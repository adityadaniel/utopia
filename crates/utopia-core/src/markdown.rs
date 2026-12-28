use crate::command::BlockKind;
use crate::ids::BlockId;
use crate::tree::PageState;

mod markers;
pub use markers::{
    literal_marker, marked_line, parse_markdown_paste, same_kind_family, stale_marker, typed_marker,
};

const INDENT: &str = "  ";

pub const CODE_LANGUAGES: &[&str] = &[
    "bash",
    "c",
    "c#",
    "c++",
    "clojure",
    "cpp",
    "cs",
    "css",
    "dart",
    "diff",
    "elixir",
    "erlang",
    "f#",
    "go",
    "golang",
    "haskell",
    "html",
    "ini",
    "java",
    "javascript",
    "js",
    "json",
    "jsx",
    "julia",
    "kotlin",
    "lua",
    "makefile",
    "markdown",
    "md",
    "nim",
    "nix",
    "objc",
    "objective-c",
    "ocaml",
    "perl",
    "php",
    "plaintext",
    "py",
    "python",
    "r",
    "ruby",
    "rust",
    "scala",
    "sh",
    "shell",
    "sql",
    "swift",
    "tex",
    "text",
    "toml",
    "ts",
    "tsx",
    "typescript",
    "vb",
    "xml",
    "yaml",
    "yml",
    "zig",
    "zsh",
];

pub fn code_language(text: &str) -> Option<(String, &str, usize)> {
    let (first, rest) = text.split_once('\n')?;
    let word = first.trim();
    if word.is_empty()
        || word.len() > 16
        || !CODE_LANGUAGES.iter().any(|l| l.eq_ignore_ascii_case(word))
    {
        return None;
    }
    let skip = first.len() + 1;
    Some((word.to_string(), rest, skip))
}

pub fn parse_outline(src: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut widths: Vec<usize> = Vec::new();
    for line in src.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let width: usize = line
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .map(|c| if c == '\t' { 4 } else { 1 })
            .sum();
        while widths.last().is_some_and(|top| *top > width) {
            widths.pop();
        }
        if widths.last() != Some(&width) {
            widths.push(width);
        }
        let depth = widths.len() - 1;
        out.push((depth, strip_marker(line.trim()).to_string()));
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutlineItem {
    pub depth: usize,
    pub text: String,
    pub kind: BlockKind,
    pub checked: bool,
}

const KIND_PREFIXES: [(&str, BlockKind, bool); 8] = [
    ("[ ] ", BlockKind::Todo, false),
    ("[x] ", BlockKind::Todo, true),
    ("> ", BlockKind::Quote, false),
    ("### ", BlockKind::Heading(3), false),
    ("## ", BlockKind::Heading(2), false),
    ("# ", BlockKind::Heading(1), false),
    ("1. ", BlockKind::Numbered, false),
    ("```", BlockKind::Code, false),
];

pub fn kind_prefix(kind: BlockKind, checked: bool) -> &'static str {
    let kind = match kind {
        BlockKind::Heading(l) => BlockKind::Heading(l.clamp(1, 3)),
        BlockKind::Todo => return if checked { "[x] " } else { "[ ] " },
        other => other,
    };
    KIND_PREFIXES
        .iter()
        .find(|(_, k, _)| *k == kind)
        .map_or("", |(p, _, _)| p)
}

pub fn split_kind_prefix(text: &str) -> (BlockKind, bool, &str) {
    KIND_PREFIXES
        .iter()
        .find_map(|(p, kind, checked)| text.strip_prefix(p).map(|rest| (*kind, *checked, rest)))
        .unwrap_or((BlockKind::Bullet, false, text))
}

fn leading_width(line: &str) -> usize {
    line.chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .map(|c| if c == '\t' { 4 } else { 1 })
        .sum()
}

fn after_columns(line: &str, columns: usize) -> &str {
    let mut seen = 0;
    for (i, c) in line.char_indices() {
        if seen >= columns || !(c == ' ' || c == '\t') {
            return &line[i..];
        }
        seen += if c == '\t' { 4 } else { 1 };
    }
    ""
}

fn starts_item(body: &str) -> bool {
    strip_marker(body) != body || matches!(body, "-" | "*" | "+")
}

pub fn parse_block_outline(src: &str) -> Vec<OutlineItem> {
    let mut out: Vec<OutlineItem> = Vec::new();
    let mut widths: Vec<usize> = Vec::new();
    let mut item_width = 0;
    for line in src.lines() {
        let width = leading_width(line);
        let body = line.trim();
        if let Some(last) = out.last_mut() {
            if width >= item_width + INDENT.len() && !starts_item(body) {
                last.text.push('\n');
                last.text
                    .push_str(after_columns(line, item_width + INDENT.len()));
                continue;
            }
        }
        if body.is_empty() {
            continue;
        }
        while widths.last().is_some_and(|top| *top > width) {
            widths.pop();
        }
        if widths.last() != Some(&width) {
            widths.push(width);
        }
        item_width = width;
        let (kind, checked, text) = split_kind_prefix(strip_marker(body));
        out.push(OutlineItem {
            depth: widths.len() - 1,
            text: text.to_string(),
            kind,
            checked,
        });
    }
    out
}

fn strip_marker(s: &str) -> &str {
    for m in ["- ", "* ", "+ "] {
        if let Some(rest) = s.strip_prefix(m) {
            return rest;
        }
    }
    if matches!(s, "-" | "*" | "+") {
        return "";
    }
    let digits = s.bytes().take_while(u8::is_ascii_digit).count();
    if digits > 0 {
        let rest = &s[digits..];
        for m in [". ", ") "] {
            if let Some(r) = rest.strip_prefix(m) {
                return r;
            }
        }
    }
    s
}

fn push_block(st: &PageState, id: &BlockId, depth: usize, out: &mut String) {
    let Some(b) = st.block(id) else { return };
    let pad = INDENT.repeat(depth);
    let prefix = match b.kind {
        BlockKind::Todo if b.checked => "[x] ".to_string(),
        BlockKind::Todo => "[ ] ".to_string(),
        BlockKind::Heading(l) => format!("{} ", "#".repeat(l.clamp(1, 3) as usize)),
        BlockKind::Quote => "> ".to_string(),
        _ => String::new(),
    };
    let mut lines = b.text.split('\n');
    let first = lines.next().unwrap_or("");
    out.push_str(&format!("{pad}- {prefix}{first}\n"));
    for l in lines {
        out.push_str(&format!("{pad}{INDENT}{l}\n"));
    }
}

pub fn blocks_to_markdown(st: &PageState, roots: &[BlockId]) -> String {
    let mut out = String::new();
    for r in roots {
        if !st.is_live(r) {
            continue;
        }
        let base = st.depth(r);
        for id in st.subtree(r, true) {
            push_block(st, &id, st.depth(&id) - base, &mut out);
        }
    }
    out
}

pub fn subtree_to_markdown(st: &PageState, id: &BlockId) -> String {
    blocks_to_markdown(st, std::slice::from_ref(id))
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn pages_to_opml(pages: &[(String, &PageState)]) -> String {
    fn outline(st: &PageState, id: &BlockId, depth: usize, out: &mut String) {
        let Some(b) = st.block(id) else { return };
        let pad = "  ".repeat(depth);
        let kids = st.live_children(Some(id));
        if kids.is_empty() {
            out.push_str(&format!(
                "{pad}<outline text=\"{}\"/>\n",
                xml_escape(&b.text)
            ));
        } else {
            out.push_str(&format!(
                "{pad}<outline text=\"{}\">\n",
                xml_escape(&b.text)
            ));
            for k in &kids {
                outline(st, k, depth + 1, out);
            }
            out.push_str(&format!("{pad}</outline>\n"));
        }
    }
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<opml version=\"2.0\">\n<head><title>Utopia export</title></head>\n<body>\n",
    );
    for (title, st) in pages {
        out.push_str(&format!("  <outline text=\"{}\">\n", xml_escape(title)));
        for r in st.live_roots() {
            outline(st, &r, 2, &mut out);
        }
        out.push_str("  </outline>\n");
    }
    out.push_str("</body>\n</opml>\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_markers_and_indentation() {
        let md = "- one\n  - two\n    * three\n- four\n\n1. five\n\t- six\n";
        assert_eq!(
            parse_outline(md),
            vec![
                (0, "one".into()),
                (1, "two".into()),
                (2, "three".into()),
                (0, "four".into()),
                (0, "five".into()),
                (1, "six".into()),
            ]
        );
    }

    #[test]
    fn dedent_to_unseen_width_clamps() {
        let items = parse_outline("a\n    b\n  c\nd");
        assert_eq!(items[1].0, 1);
        assert_eq!(items[2].0, 1);
        assert_eq!(items[3].0, 0);
    }

    #[test]
    fn opml_escapes_and_nests() {
        use crate::command::{BlockKind, Command, PageMeta};
        let mut st = PageState::new("p".into(), PageMeta::default());
        for (id, parent, text) in [("a", None, "A & <b>"), ("b", Some("a"), "child \"q\"")] {
            st.apply(
                &Command::InsertBlock {
                    id: id.into(),
                    parent: parent.map(Into::into),
                    after: None,
                    text: text.into(),
                    kind: BlockKind::Bullet,
                },
                0,
            )
            .unwrap();
        }
        let x = pages_to_opml(&[("Page".into(), &st)]);
        assert!(x.contains("<outline text=\"A &amp; &lt;b&gt;\">"));
        assert!(x.contains("<outline text=\"child &quot;q&quot;\"/>"));
        assert!(x.trim_end().ends_with("</opml>"));
    }

    #[test]
    fn plain_lines_keep_relative_indent() {
        assert_eq!(
            parse_outline("  x\n    y\n  z"),
            vec![(0, "x".into()), (1, "y".into()), (0, "z".into())]
        );
    }

    #[test]
    fn ex_9_the_outline_format_is_unchanged() {
        use crate::command::{BlockKind, Command, PageMeta};
        let mut st = PageState::new("p".into(), PageMeta::default());
        let rows: [(&str, Option<&str>, &str, BlockKind); 7] = [
            ("a", None, "Plain [[Link]]", BlockKind::Bullet),
            ("b", Some("a"), "two\nlines", BlockKind::Todo),
            ("c", Some("a"), "Head", BlockKind::Heading(2)),
            ("d", None, "said", BlockKind::Quote),
            ("e", None, "rust\nfn x() {}", BlockKind::Code),
            ("f", None, "first", BlockKind::Numbered),
            ("g", Some("f"), "#tag", BlockKind::Bullet),
        ];
        let mut last: std::collections::HashMap<Option<&str>, &str> = Default::default();
        for (id, parent, text, kind) in rows {
            st.apply(
                &Command::InsertBlock {
                    id: id.into(),
                    parent: parent.map(Into::into),
                    after: last.get(&parent).map(|a| (*a).into()),
                    text: text.into(),
                    kind,
                },
                0,
            )
            .unwrap();
            last.insert(parent, id);
        }
        assert_eq!(
            blocks_to_markdown(&st, &st.live_roots()),
            "- Plain [[Link]]\n  - [ ] two\n    lines\n  - ## Head\n- > said\n- rust\n  fn x() {}\n- first\n  - #tag\n"
        );
    }
}
