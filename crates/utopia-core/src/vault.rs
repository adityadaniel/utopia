use std::ops::Range;

use crate::command::BlockKind;
use crate::ids::BlockId;
use crate::inline::{is_tag_char, parse, plain_text, Inline, Mark};
use crate::markdown::code_language;
use crate::tree::PageState;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockTarget {
    pub file: String,
    pub anchor: String,
    pub label: String,
}

pub trait VaultLinks {
    fn page_file(&self, target: &str) -> String;
    fn block(&self, uid: &str) -> Option<BlockTarget>;
    fn attachment(&self, hash: &str) -> Option<String>;
    fn anchor(&self, id: &BlockId) -> Option<String>;
}

const LABEL_CHARS: usize = 80;

fn split_lines(text: &str) -> impl Iterator<Item = &str> {
    text.split(['\n', '\r'])
}

pub fn block_label(text: &str) -> String {
    let first = plain_text(
        split_lines(text)
            .find(|l| !l.trim().is_empty())
            .unwrap_or(""),
    );
    let clean: String = first
        .chars()
        .map(|c| {
            if matches!(c, '[' | ']' | '|' | '#' | '^') {
                ' '
            } else {
                c
            }
        })
        .collect();
    let words: Vec<&str> = clean.split_whitespace().collect();
    let joined = words.join(" ");
    if joined.chars().count() <= LABEL_CHARS {
        joined
    } else {
        let cut: String = joined.chars().take(LABEL_CHARS - 1).collect();
        format!("{}…", cut.trim_end())
    }
}

pub fn is_obsidian_tag(name: &str) -> bool {
    !name.is_empty() && name.chars().all(is_tag_char) && name.chars().any(|c| !c.is_ascii_digit())
}

fn wikilink(file: &str, text: &str) -> String {
    if file == text {
        format!("[[{file}]]")
    } else {
        format!("[[{file}|{text}]]")
    }
}

pub fn rewrite_inline(src: &str, links: &dyn VaultLinks) -> String {
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    collect_edits(src, &parse(src), links, &mut edits);
    let bangs: Vec<(Range<usize>, String)> = edits
        .iter()
        .filter(|(r, rep)| {
            rep.starts_with("[[")
                && src[..r.start].ends_with('!')
                && !src[..r.start].ends_with("\\!")
        })
        .map(|(r, _)| (r.start - 1..r.start, "\\!".to_string()))
        .collect();
    edits.extend(bangs);
    edits.sort_by_key(|(r, _)| r.start);
    let mut out = String::with_capacity(src.len() + 16 * edits.len());
    let mut at = 0;
    for (r, rep) in edits {
        out.push_str(&src[at..r.start]);
        out.push_str(&rep);
        at = r.end;
    }
    out.push_str(&src[at..]);
    out
}

fn collect_edits(
    src: &str,
    nodes: &[Inline],
    links: &dyn VaultLinks,
    edits: &mut Vec<(Range<usize>, String)>,
) {
    for n in nodes {
        match n {
            Inline::Emph {
                mark,
                children,
                range,
            } => {
                if *mark == Mark::Highlight {
                    edits.push((range.start..range.start + 2, "==".into()));
                    edits.push((range.end - 2..range.end, "==".into()));
                }
                collect_edits(src, children, links, edits);
            }
            Inline::PageRef { title, range } => {
                edits.push((range.clone(), wikilink(&links.page_file(title), title)));
            }
            Inline::Tag { title, range, .. } => {
                let glued = src[range.end..]
                    .chars()
                    .next()
                    .is_some_and(|c| is_tag_char(c) || c == '/');
                let rep = if is_obsidian_tag(title) && !glued {
                    format!("#{title}")
                } else {
                    wikilink(&links.page_file(title), title)
                };
                edits.push((range.clone(), rep));
            }
            Inline::BlockRef { uid, range } => {
                if let Some(t) = links.block(uid) {
                    let target = format!("{}#^{}", t.file, t.anchor);
                    let rep = if t.label.is_empty() {
                        format!("[[{target}]]")
                    } else {
                        format!("[[{target}|{}]]", t.label)
                    };
                    edits.push((range.clone(), rep));
                }
            }
            Inline::Embed { uid, range } => {
                if let Some(t) = links.block(uid) {
                    edits.push((range.clone(), format!("![[{}#^{}]]", t.file, t.anchor)));
                }
            }
            Inline::Link { text, url, range } => {
                if let Some(rep) = attachment_link(&src[range.clone()], text, url, links) {
                    edits.push((range.clone(), rep));
                }
            }
            Inline::Text(_) | Inline::Code { .. } => {}
        }
    }
}

fn attachment_link(slice: &str, text: &str, url: &str, links: &dyn VaultLinks) -> Option<String> {
    if let Some(hash) = url.strip_prefix("blob:") {
        let path = links.attachment(hash)?;
        if slice.starts_with("![") || slice.starts_with("{{") {
            return Some(format!("![[{path}]]"));
        }
        return Some(wikilink(&path, text));
    }
    let (hash, page) = url.strip_prefix("pdfpage:")?.split_once('#')?;
    let path = links.attachment(hash)?;
    Some(format!("[[{path}#page={page}|{text}]]"))
}

fn is_thematic_break(rest: &str) -> bool {
    let mut marks = rest.bytes().filter(|b| !matches!(b, b' ' | b'\t'));
    let Some(first) = marks.next() else {
        return false;
    };
    let mut n = 1;
    for b in marks {
        if b != first {
            return false;
        }
        n += 1;
    }
    n >= 3
}

fn is_table_delimiter(rest: &str) -> bool {
    let t = rest.trim_end();
    t.contains('|')
        && t.contains('-')
        && t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ' | '\t'))
}

const HTML_BLOCK_TAGS: &[&str] = &[
    "address",
    "article",
    "aside",
    "base",
    "basefont",
    "blockquote",
    "body",
    "caption",
    "center",
    "col",
    "colgroup",
    "dd",
    "details",
    "dialog",
    "dir",
    "div",
    "dl",
    "dt",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "frame",
    "frameset",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "head",
    "header",
    "hr",
    "html",
    "iframe",
    "legend",
    "li",
    "link",
    "main",
    "menu",
    "menuitem",
    "nav",
    "noframes",
    "ol",
    "optgroup",
    "option",
    "p",
    "param",
    "search",
    "section",
    "summary",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "title",
    "tr",
    "track",
    "ul",
];

const HTML_RAW_TAGS: &[&str] = &["pre", "script", "style", "textarea"];

fn is_html_block_start(rest: &str) -> bool {
    let lower = rest.to_ascii_lowercase();
    if lower.starts_with("<!--") || lower.starts_with("<?") || lower.starts_with("<![cdata[") {
        return true;
    }
    let b = lower.as_bytes();
    if b.len() > 2 && b[1] == b'!' && b[2].is_ascii_alphabetic() {
        return true;
    }
    let closing = lower.starts_with("</");
    let name_at = if closing { 2 } else { 1 };
    let name_len = lower[name_at..]
        .bytes()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == b'-')
        .count();
    if name_len == 0 || !b[name_at].is_ascii_alphabetic() {
        return false;
    }
    let name = &lower[name_at..name_at + name_len];
    let after = &lower[name_at + name_len..];
    let ends_tag =
        after.is_empty() || after.starts_with([' ', '\t', '>']) || after.starts_with("/>");
    if !ends_tag {
        return false;
    }
    if !closing && HTML_RAW_TAGS.contains(&name) {
        return true;
    }
    if HTML_BLOCK_TAGS.contains(&name) {
        return true;
    }
    let line = lower.trim_end();
    line.ends_with('>') && !line[1..].contains('<')
}

fn block_marker_at(rest: &str) -> Option<usize> {
    let b = rest.as_bytes();
    let spaced = |i: usize| i == b.len() || matches!(b[i], b' ' | b'\t');
    if is_table_delimiter(rest) {
        return Some(0);
    }
    match *b.first()? {
        b'[' => rest
            .find(']')
            .is_some_and(|close| close > 1 && rest[close + 1..].starts_with(':'))
            .then_some(0),
        b'<' => is_html_block_start(rest).then_some(0),
        b'#' => {
            let n = b.iter().take_while(|c| **c == b'#').count();
            (n <= 6 && spaced(n)).then_some(0)
        }
        b'>' => Some(0),
        b'-' if rest.trim_end().bytes().all(|c| c == b'-') => Some(0),
        b'-' | b'*' | b'+' => (spaced(1) || is_thematic_break(rest)).then_some(0),
        b'_' => is_thematic_break(rest).then_some(0),
        b'=' => rest.trim_end().bytes().all(|c| c == b'=').then_some(0),
        b'`' => rest.starts_with("```").then_some(0),
        b'~' => rest.starts_with("~~~").then_some(0),
        b'0'..=b'9' => {
            let d = b.iter().take_while(|c| c.is_ascii_digit()).count();
            (d <= 9 && d < b.len() && matches!(b[d], b'.' | b')') && spaced(d + 1)).then_some(d)
        }
        _ => None,
    }
}

pub fn escape_line(line: &str) -> String {
    let rest = line.trim_start_matches([' ', '\t']);
    let pad = &line[..line.len() - rest.len()];
    match block_marker_at(rest) {
        Some(at) => format!("{pad}{}\\{}", &rest[..at], &rest[at..]),
        None => line.to_string(),
    }
}

fn fence_for(code: &str) -> String {
    let mut longest = 0;
    let mut run = 0;
    for c in code.chars() {
        if c == '`' {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    "`".repeat(longest.max(2) + 1)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Family {
    Dash,
    Ordered,
}

fn family(kind: BlockKind) -> Family {
    if kind == BlockKind::Numbered {
        Family::Ordered
    } else {
        Family::Dash
    }
}

struct Unit {
    text: String,
    list: Option<Family>,
    trailing: Option<Family>,
}

struct Run {
    family: Family,
    alt: bool,
    number: usize,
}

struct Doc<'a> {
    st: &'a PageState,
    links: &'a dyn VaultLinks,
    units: Vec<Unit>,
    run: Option<Run>,
}

fn push_lines(out: &mut String, first_prefix: &str, cont: &str, lines: &[String]) {
    for (i, l) in lines.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let prefix = if i == 0 { first_prefix } else { cont };
        if l.is_empty() {
            out.push_str(prefix.trim_end());
        } else {
            out.push_str(prefix);
            out.push_str(l);
        }
    }
}

impl Doc<'_> {
    fn visible(&self, ids: &[BlockId]) -> Vec<BlockId> {
        let mut out = Vec::new();
        for id in ids {
            let Some(b) = self.st.block(id) else { continue };
            let hollow = b.kind != BlockKind::Todo
                && b.text.trim().is_empty()
                && self.links.anchor(id).is_none();
            if hollow {
                out.extend(self.visible(&self.st.live_children(Some(id))));
            } else {
                out.push(id.clone());
            }
        }
        out
    }

    fn content_lines(&self, text: &str) -> Vec<String> {
        let rewritten = rewrite_inline(text, self.links).replace("\r\n", "\n");
        let lines: Vec<&str> = split_lines(&rewritten)
            .map(|l| l.trim_matches([' ', '\t']))
            .collect();
        let start = lines.iter().position(|l| !l.is_empty());
        let end = lines.iter().rposition(|l| !l.is_empty());
        match (start, end) {
            (Some(a), Some(z)) => lines[a..=z].iter().map(|l| l.to_string()).collect(),
            _ => vec![String::new()],
        }
    }

    fn text_lines(&self, text: &str) -> Vec<String> {
        let lines = self.content_lines(text);
        lines
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let open_label = l.starts_with('[')
                    && !l.contains(']')
                    && lines[i + 1..].iter().any(|later| later.contains("]:"));
                if open_label {
                    format!("\\{l}")
                } else {
                    escape_line(l)
                }
            })
            .collect()
    }

    fn heading_lines(&self, level: u8, text: &str) -> Vec<String> {
        let mut lines = self.content_lines(text).into_iter();
        let hashes = "#".repeat(level.clamp(1, 3) as usize);
        let first = lines.next().unwrap_or_default();
        let kept = first.trim_end_matches('#');
        let first = if first.ends_with('#') && (kept.is_empty() || kept.ends_with([' ', '\t'])) {
            format!("{kept}\\{}", &first[kept.len()..])
        } else {
            first
        };
        let mut out = vec![format!("{hashes} {first}")];
        out.extend(lines.map(|l| escape_line(&l)));
        out
    }

    fn code_lines(text: &str) -> Vec<String> {
        let (lang, body) = match code_language(text) {
            Some((lang, body, _)) => (lang, body),
            None => (String::new(), text),
        };
        let fence = fence_for(body);
        let mut out = vec![format!("{fence}{lang}")];
        out.extend(body.split('\n').map(str::to_string));
        out.push(fence);
        out
    }

    fn quote_lines(&self, text: &str) -> Vec<String> {
        self.text_lines(text)
            .into_iter()
            .map(|l| {
                if l.is_empty() {
                    ">".to_string()
                } else {
                    format!("> {l}")
                }
            })
            .collect()
    }

    fn with_anchor(lines: &mut [String], anchor: Option<&String>) {
        if let (Some(a), Some(last)) = (anchor, lines.last_mut()) {
            if last.is_empty() {
                last.push('^');
            } else {
                last.push_str(" ^");
            }
            last.push_str(a);
        }
    }

    fn item(&self, out: &mut String, id: &BlockId, indent: &str, marker: &str) {
        let Some(b) = self.st.block(id) else { return };
        let cont = format!("{indent}{}", " ".repeat(marker.len()));
        let anchor = self.links.anchor(id);
        let first = format!("{indent}{marker}");
        match b.kind {
            BlockKind::Code => {
                let lines = Self::code_lines(&b.text);
                push_lines(out, &first, &cont, &lines);
                if let Some(a) = &anchor {
                    out.push('\n');
                    out.push_str(&format!("{cont}^{a}"));
                }
            }
            kind => {
                let mut lines = match kind {
                    BlockKind::Heading(l) => self.heading_lines(l, &b.text),
                    BlockKind::Quote => self.quote_lines(&b.text),
                    _ => self.text_lines(&b.text),
                };
                let looks_checked = ["[ ]", "[x]", "[X]"].iter().any(|box_| {
                    lines[0]
                        .strip_prefix(box_)
                        .is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '\t']))
                });
                if matches!(kind, BlockKind::Bullet | BlockKind::Numbered) && looks_checked {
                    lines[0].insert(0, '\\');
                }
                if kind == BlockKind::Todo {
                    let check = if b.checked { "[x]" } else { "[ ]" };
                    let head = &mut lines[0];
                    *head = if head.is_empty() {
                        check.to_string()
                    } else {
                        format!("{check} {head}")
                    };
                }
                Self::with_anchor(&mut lines, anchor.as_ref());
                push_lines(out, &first, &cont, &lines);
            }
        }
        let kids = self.visible(&self.st.live_children(Some(id)));
        if !kids.is_empty() {
            out.push('\n');
            self.list(out, &kids, &cont);
        }
    }

    fn list(&self, out: &mut String, ids: &[BlockId], indent: &str) {
        let mut number = 0;
        for (i, id) in self.visible(ids).iter().enumerate() {
            let Some(b) = self.st.block(id) else { continue };
            if i > 0 {
                out.push('\n');
            }
            let marker = if b.kind == BlockKind::Numbered {
                number += 1;
                format!("{number}. ")
            } else {
                number = 0;
                "- ".to_string()
            };
            self.item(out, id, indent, &marker);
        }
    }

    fn trailing(&self, kids: &[BlockId]) -> Option<Family> {
        kids.last()
            .and_then(|k| self.st.block(k))
            .map(|b| family(b.kind))
    }

    fn push(&mut self, text: String, list: Option<Family>, trailing: Option<Family>) {
        if list.is_none() {
            self.run = None;
        }
        self.units.push(Unit {
            text,
            list,
            trailing,
        });
    }

    fn section(&mut self, ids: &[BlockId]) {
        for id in self.visible(ids) {
            self.section_block(&id);
        }
    }

    fn section_block(&mut self, id: &BlockId) {
        let Some(b) = self.st.block(id) else { return };
        let kids = self.visible(&self.st.live_children(Some(id)));
        let anchor = self.links.anchor(id);
        match b.kind {
            BlockKind::Heading(l) => {
                let mut lines = self.heading_lines(l, &b.text);
                Self::with_anchor(&mut lines[..1], anchor.as_ref());
                self.push(lines.join("\n"), None, None);
                self.section(&kids);
            }
            BlockKind::Todo | BlockKind::Numbered => {
                let fam = family(b.kind);
                let run = match self.run.take() {
                    Some(r)
                        if r.family == fam
                            && self.units.last().is_some_and(|u| u.list == Some(fam)) =>
                    {
                        Run {
                            number: r.number + 1,
                            ..r
                        }
                    }
                    _ => Run {
                        family: fam,
                        alt: self.units.last().is_some_and(|u| u.trailing == Some(fam)),
                        number: 1,
                    },
                };
                let marker = match (fam, run.alt) {
                    (Family::Dash, false) => "- ".to_string(),
                    (Family::Dash, true) => "* ".to_string(),
                    (Family::Ordered, false) => format!("{}. ", run.number),
                    (Family::Ordered, true) => format!("{}) ", run.number),
                };
                let mut out = String::new();
                self.item(&mut out, id, "", &marker);
                self.push(out, Some(fam), None);
                self.run = Some(run);
            }
            kind => {
                let mut out = String::new();
                match kind {
                    BlockKind::Code | BlockKind::Quote => {
                        let lines = if kind == BlockKind::Code {
                            Self::code_lines(&b.text)
                        } else {
                            self.quote_lines(&b.text)
                        };
                        out.push_str(&lines.join("\n"));
                        if let Some(a) = &anchor {
                            out.push_str(&format!("\n\n^{a}"));
                        }
                    }
                    _ => {
                        let mut lines = self.text_lines(&b.text);
                        Self::with_anchor(&mut lines, anchor.as_ref());
                        out.push_str(&lines.join("\n"));
                    }
                }
                if !kids.is_empty() {
                    if !out.is_empty() {
                        out.push('\n');
                    }
                    self.list(&mut out, &kids, "");
                }
                let trailing = self.trailing(&kids);
                self.push(out, None, trailing);
            }
        }
    }
}

fn yaml_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn frontmatter(aliases: &[String]) -> String {
    if aliases.is_empty() {
        return String::new();
    }
    let mut out = String::from("---\naliases:\n");
    for a in aliases {
        out.push_str("  - ");
        out.push_str(&yaml_quote(a));
        out.push('\n');
    }
    out.push_str("---\n");
    out
}

pub fn page_document(st: &PageState, aliases: &[String], links: &dyn VaultLinks) -> String {
    let mut doc = Doc {
        st,
        links,
        units: Vec::new(),
        run: None,
    };
    doc.section(&st.live_roots());
    let mut body = String::new();
    let mut prev: Option<Family> = None;
    for (i, u) in doc.units.iter().enumerate() {
        if i > 0 {
            let tight = u.list.is_some() && u.list == prev;
            body.push_str(if tight { "\n" } else { "\n\n" });
        }
        body.push_str(&u.text);
        prev = u.list;
    }
    let mut out = frontmatter(aliases);
    if !body.is_empty() {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&body);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::command::{Command, PageMeta};
    use BlockKind::{Bullet, Code, Heading, Numbered, Quote, Todo};

    #[derive(Default)]
    struct Fake {
        files: HashMap<String, String>,
        blocks: HashMap<String, BlockTarget>,
        blobs: HashMap<String, String>,
        anchors: HashMap<String, String>,
    }

    impl VaultLinks for Fake {
        fn page_file(&self, target: &str) -> String {
            self.files
                .get(target)
                .cloned()
                .unwrap_or_else(|| target.to_string())
        }
        fn block(&self, uid: &str) -> Option<BlockTarget> {
            self.blocks.get(uid).cloned()
        }
        fn attachment(&self, hash: &str) -> Option<String> {
            self.blobs.get(hash).cloned()
        }
        fn anchor(&self, id: &BlockId) -> Option<String> {
            self.anchors.get(id.as_str()).cloned()
        }
    }

    fn page(rows: &[(usize, BlockKind, &str)]) -> PageState {
        let mut st = PageState::new("p".into(), PageMeta::default());
        let mut stack: Vec<BlockId> = Vec::new();
        for (n, &(depth, kind, text)) in rows.iter().enumerate() {
            let id = BlockId(format!("b{n}"));
            let parent = depth.checked_sub(1).map(|d| stack[d].clone());
            let after = stack.get(depth).cloned();
            st.apply(
                &Command::InsertBlock {
                    id: id.clone(),
                    parent,
                    after,
                    text: text.into(),
                    kind,
                },
                0,
            )
            .unwrap();
            stack.truncate(depth);
            stack.push(id);
        }
        st
    }

    fn doc(rows: &[(usize, BlockKind, &str)]) -> String {
        page_document(&page(rows), &[], &Fake::default())
    }

    #[test]
    fn ex_2_top_level_blocks_are_paragraphs_not_bullets() {
        assert_eq!(
            doc(&[(0, Bullet, "One"), (0, Bullet, "Two")]),
            "One\n\nTwo\n"
        );
    }

    #[test]
    fn ex_2_each_kind_is_native_markdown() {
        let mut st = page(&[
            (0, Heading(1), "Big"),
            (0, Heading(3), "Small"),
            (0, Quote, "Said\nonce"),
            (0, Code, "rust\nfn main() {}"),
            (0, Code, "no language here"),
            (0, Numbered, "First"),
            (0, Numbered, "Second"),
            (0, Todo, "Open"),
            (0, Todo, "Done"),
        ]);
        st.apply(
            &Command::SetBlockKind {
                id: BlockId("b8".into()),
                kind: Todo,
                checked: true,
            },
            0,
        )
        .unwrap();
        assert_eq!(
            page_document(&st, &[], &Fake::default()),
            "# Big\n\n### Small\n\n> Said\n> once\n\n```rust\nfn main() {}\n```\n\n```\nno language here\n```\n\n1. First\n2. Second\n\n- [ ] Open\n- [x] Done\n"
        );
    }

    #[test]
    fn ex_2_a_headings_children_are_its_section() {
        assert_eq!(
            doc(&[
                (0, Heading(2), "Scope"),
                (1, Bullet, "A paragraph in the section"),
                (1, Heading(3), "Detail"),
                (2, Bullet, "Deeper prose"),
                (0, Bullet, "After"),
            ]),
            "## Scope\n\nA paragraph in the section\n\n### Detail\n\nDeeper prose\n\nAfter\n"
        );
    }

    #[test]
    fn ex_2_a_paragraphs_children_are_a_list_right_under_it() {
        assert_eq!(
            doc(&[
                (0, Bullet, "Parent"),
                (1, Bullet, "child"),
                (2, Numbered, "grandchild"),
                (3, Bullet, "under a number"),
                (1, Todo, "task"),
                (2, Quote, "quoted"),
                (1, Code, "sh\nls\n\necho"),
            ]),
            "Parent\n- child\n  1. grandchild\n     - under a number\n- [ ] task\n  - > quoted\n- ```sh\n  ls\n\n  echo\n  ```\n"
        );
    }

    #[test]
    fn ex_2_a_top_level_list_after_a_childrens_list_does_not_join_it() {
        assert_eq!(
            doc(&[
                (0, Bullet, "Questions"),
                (1, Bullet, "by hand?"),
                (0, Todo, "Book the room"),
                (0, Todo, "Send invites"),
                (0, Bullet, "Steps"),
                (1, Numbered, "one"),
                (0, Numbered, "Top"),
            ]),
            "Questions\n- by hand?\n\n* [ ] Book the room\n* [ ] Send invites\n\nSteps\n1. one\n\n1) Top\n"
        );
    }

    #[test]
    fn ex_2_multi_line_blocks_keep_their_lines_and_cannot_start_constructs() {
        assert_eq!(
            doc(&[
                (0, Bullet, "two lines\n- not a list\n# not a heading"),
                (0, Bullet, "item"),
                (1, Bullet, "first\nsecond"),
                (0, Bullet, "1. not a number"),
            ]),
            "two lines\n\\- not a list\n\\# not a heading\n\nitem\n- first\n  second\n\n1\\. not a number\n"
        );
    }

    #[test]
    fn ex_2_escape_line_only_touches_block_starts() {
        for (line, want) in [
            ("# x", "\\# x"),
            ("#tag", "#tag"),
            ("> q", "\\> q"),
            ("- a", "\\- a"),
            ("-", "\\-"),
            ("-x", "-x"),
            ("--", "\\--"),
            ("* a", "\\* a"),
            ("**bold**", "**bold**"),
            ("---", "\\---"),
            ("_ _ _", "\\_ _ _"),
            ("_italic_", "_italic_"),
            ("===", "\\==="),
            ("==mark==", "==mark=="),
            ("```", "\\```"),
            ("12. x", "12\\. x"),
            ("3) x", "3\\) x"),
            ("2026. A year", "2026\\. A year"),
            ("3.5 apples", "3.5 apples"),
            ("  - x", "  \\- x"),
            ("[1]: https://e.com", "\\[1]: https://e.com"),
            ("[^1]: a note", "\\[^1]: a note"),
            ("[[Ana]]: said hi", "[[Ana]]: said hi"),
            ("[x] done", "[x] done"),
            ("<details>", "\\<details>"),
            ("</div>", "\\</div>"),
            ("<!-- c -->", "\\<!-- c -->"),
            ("< 3", "< 3"),
            ("<https://e.com>", "<https://e.com>"),
            ("<a@b.co>", "<a@b.co>"),
            ("<b>bold</b> text", "<b>bold</b> text"),
            ("<b>", "\\<b>"),
            ("<summary> is neat", "\\<summary> is neat"),
            ("<pre class=\"x\">", "\\<pre class=\"x\">"),
            ("<?php", "\\<?php"),
            ("<!DOCTYPE html>", "\\<!DOCTYPE html>"),
            ("--- | ---", "\\--- | ---"),
            ("|:-|-:|", "\\|:-|-:|"),
            ("a | b", "a | b"),
            ("plain", "plain"),
        ] {
            assert_eq!(escape_line(line), want, "{line:?}");
        }
    }

    #[test]
    fn ex_2_a_fence_outlasts_backticks_in_the_code() {
        assert_eq!(
            doc(&[(0, Code, "md\n```\ninner\n```")]),
            "````md\n```\ninner\n```\n````\n"
        );
    }

    #[test]
    fn ex_2_empty_blocks_vanish_and_their_children_take_their_place() {
        assert_eq!(doc(&[(0, Bullet, "a"), (0, Bullet, "  ")]), "a\n");
        assert_eq!(doc(&[]), "");
        assert_eq!(
            doc(&[
                (0, Bullet, "Parent"),
                (1, Bullet, ""),
                (1, Bullet, "after an empty child"),
                (0, Bullet, "Nested"),
                (1, Bullet, "a"),
                (2, Numbered, ""),
                (2, Bullet, ""),
                (3, Bullet, "under an empty one"),
                (0, Todo, "task"),
                (0, Bullet, ""),
                (1, Todo, "hoisted to the top"),
                (0, Heading(2), ""),
                (1, Bullet, "under an empty heading"),
            ]),
            "Parent\n- after an empty child\n\nNested\n- a\n  - under an empty one\n\n* [ ] task\n* [ ] hoisted to the top\n\nunder an empty heading\n"
        );
        assert_eq!(doc(&[(0, Bullet, "x"), (1, Todo, "")]), "x\n- [ ]\n");
    }

    #[test]
    fn ex_4_links_name_the_file_and_keep_the_text() {
        let mut f = Fake::default();
        f.files.insert("the board".into(), "Atlas Launch".into());
        f.files
            .insert("November 30th, 2026".into(), "2026-11-30".into());
        let st = page(&[(
            0,
            Bullet,
            "[[Atlas Launch]], [[the board]] and **[[November 30th, 2026]]**",
        )]);
        assert_eq!(
            page_document(&st, &[], &f),
            "[[Atlas Launch]], [[Atlas Launch|the board]] and **[[2026-11-30|November 30th, 2026]]**\n"
        );
    }

    #[test]
    fn ex_5_tags_stay_tags_only_where_obsidian_takes_them() {
        assert_eq!(
            doc(&[(0, Bullet, "#beta #2026 #[[Multi Word]] #[[atlas]] #x-1_y")]),
            "#beta [[2026]] [[Multi Word]] #atlas #x-1_y\n"
        );
        assert!(is_obsidian_tag("y1984"));
        assert!(!is_obsidian_tag("1984"));
        assert!(!is_obsidian_tag("two words"));
    }

    #[test]
    fn ex_6_block_refs_and_embeds_point_at_anchors() {
        let mut f = Fake::default();
        f.blocks.insert(
            "LIVE".into(),
            BlockTarget {
                file: "Ana".into(),
                anchor: "LIVE".into(),
                label: "Prefers a summary".into(),
            },
        );
        let st = page(&[
            (0, Bullet, "As ((LIVE)) says"),
            (0, Bullet, "{{embed: ((LIVE))}}"),
            (0, Bullet, "Gone: ((GONE)) and {{embed: ((GONE))}}"),
        ]);
        assert_eq!(
            page_document(&st, &[], &f),
            "As [[Ana#^LIVE|Prefers a summary]] says\n\n![[Ana#^LIVE]]\n\nGone: ((GONE)) and {{embed: ((GONE))}}\n"
        );
    }

    #[test]
    fn ex_6_anchors_sit_where_obsidian_reads_them() {
        let mut f = Fake::default();
        for n in 0..8 {
            f.anchors.insert(format!("b{n}"), format!("a{n}"));
        }
        let st = page(&[
            (0, Bullet, "para\nlast line"),
            (0, Bullet, "parent item"),
            (1, Bullet, "child with kids"),
            (2, Bullet, "grandchild"),
            (0, Quote, "q"),
            (0, Code, "x"),
            (0, Heading(2), "Head"),
            (0, Todo, "task"),
        ]);
        assert_eq!(
            page_document(&st, &[], &f),
            "para\nlast line ^a0\n\nparent item ^a1\n- child with kids ^a2\n  - grandchild ^a3\n\n> q\n\n^a4\n\n```\nx\n```\n\n^a5\n\n## Head ^a6\n\n- [ ] task ^a7\n"
        );
    }

    #[test]
    fn ex_6_labels_are_plain_single_line_text() {
        assert_eq!(
            block_label("**Bold** [[Page|x]] #tag ((abc))\nsecond line"),
            "Bold Page x tag ((abc))"
        );
        assert_eq!(
            block_label(&"word ".repeat(40)).chars().count(),
            LABEL_CHARS
        );
    }

    #[test]
    fn ex_7_attachments_embed_or_link_by_path() {
        let h = "a".repeat(64);
        let mut f = Fake::default();
        f.blobs.insert(h.clone(), "attachments/paper.pdf".into());
        let src = format!(
            "![cat](blob:{h}) [paper.pdf](blob:{h}) {{{{pdf: blob:{h}}}}} {}",
            crate::attach::highlight_markup(&h, 2, &[[0.1, 0.1, 0.2, 0.2]])
        );
        assert_eq!(
            rewrite_inline(&src, &f),
            "![[attachments/paper.pdf]] [[attachments/paper.pdf|paper.pdf]] ![[attachments/paper.pdf]] [[attachments/paper.pdf#page=3|p. 3]]"
        );
        let missing = format!("[x](blob:{})", "b".repeat(64));
        assert_eq!(rewrite_inline(&missing, &f), missing);
    }

    #[test]
    fn ex_8_attributes_queries_and_marks() {
        assert_eq!(
            doc(&[
                (0, Bullet, "status:: in progress"),
                (0, Bullet, "{{query: {and: [[a]] [[b]]}}}"),
                (0, Bullet, "^^marked^^ \\[[not]] `[[code]]` https://x.org/#y"),
            ]),
            "status:: in progress\n\n{{query: {and: [[a]] [[b]]}}}\n\n==marked== \\[[not]] `[[code]]` https://x.org/#y\n"
        );
    }

    #[test]
    fn ex_3_frontmatter_only_when_there_is_something_to_say() {
        let st = page(&[(0, Bullet, "body")]);
        assert_eq!(
            page_document(&st, &["the \"board\": #1".into()], &Fake::default()),
            "---\naliases:\n  - \"the \\\"board\\\": #1\"\n---\n\nbody\n"
        );
        assert_eq!(frontmatter(&[]), "");
    }

    #[test]
    fn ex_2_a_blank_first_line_never_leaves_a_bare_marker() {
        for (child, want) in [
            ((1, Bullet, "\nfoo"), "Parent\n- foo\n"),
            ((1, Bullet, " \nfoo"), "Parent\n- foo\n"),
            ((1, Numbered, "\nfoo"), "Parent\n1. foo\n"),
            ((1, Bullet, "foo\n\n"), "Parent\n- foo\n"),
            ((1, Bullet, "    x"), "Parent\n- x\n"),
        ] {
            assert_eq!(doc(&[(0, Bullet, "Parent"), child]), want, "{child:?}");
        }
        assert_eq!(
            doc(&[(0, Bullet, "Top"), (1, Bullet, "a"), (2, Bullet, "\nfoo")]),
            "Top\n- a\n  - foo\n"
        );
        assert_eq!(doc(&[(0, Bullet, "\n\nlead\n  tail  \n")]), "lead\ntail\n");
        for child in ["\r\nfoo", "\rfoo", " \r\n foo\r\n"] {
            assert_eq!(
                doc(&[(0, Bullet, "Parent"), (1, Bullet, child)]),
                "Parent\n- foo\n",
                "{child:?}"
            );
        }
        assert_eq!(doc(&[(0, Bullet, "***\r")]), "\\***\n");
    }

    #[test]
    fn ex_2_leading_spaces_never_nest_or_make_code() {
        assert_eq!(
            doc(&[
                (0, Bullet, "Parent"),
                (1, Bullet, "kid"),
                (0, Bullet, "  indented text"),
                (0, Todo, "a"),
                (0, Bullet, "    four spaces"),
            ]),
            "Parent\n- kid\n\nindented text\n\n- [ ] a\n\nfour spaces\n"
        );
    }

    #[test]
    fn ex_2_html_reference_and_table_lines_stay_text() {
        assert_eq!(
            doc(&[
                (0, Bullet, "<details>"),
                (1, Bullet, "a"),
                (1, Bullet, "b"),
                (0, Bullet, "[1]: https://example.com"),
                (0, Bullet, "a | b\n--- | ---\n1 | 2"),
            ]),
            "\\<details>\n- a\n- b\n\n\\[1]: https://example.com\n\na | b\n\\--- | ---\n1 | 2\n"
        );
    }

    #[test]
    fn ex_2_a_heading_keeps_a_trailing_hash() {
        assert_eq!(
            doc(&[
                (0, Heading(2), "Issue #"),
                (0, Heading(2), "C#"),
                (0, Heading(1), "##")
            ]),
            "## Issue \\#\n\n## C#\n\n# \\##\n"
        );
    }

    #[test]
    fn ex_4_a_bang_before_a_link_never_makes_an_embed() {
        assert_eq!(
            doc(&[(0, Bullet, "Done![[Page]] and !#[[Two Words]] and wow!")]),
            "Done\\![[Page]] and \\![[Two Words]] and wow!\n"
        );
    }

    #[test]
    fn ex_5_a_tag_glued_to_tag_characters_becomes_a_link() {
        assert_eq!(
            doc(&[(0, Bullet, "#[[beta]]s #[[beta]]-2 #beta/x #[[beta]] #beta.")]),
            "[[beta]]s [[beta]]-2 [[beta]]/x #beta #beta.\n"
        );
    }

    #[test]
    fn ex_6_code_is_never_rewritten() {
        let mut f = Fake::default();
        f.files.insert("the board".into(), "Atlas".into());
        f.files
            .insert("November 30th, 2026".into(), "2026-11-30".into());
        f.blocks.insert(
            "LIVE".into(),
            BlockTarget {
                file: "Ana".into(),
                anchor: "LIVE".into(),
                label: "x".into(),
            },
        );
        let st = page(&[
            (
                0,
                Code,
                "md\n[[the board]] ((LIVE)) [[November 30th, 2026]] ^^hi^^ #[[a b]]",
            ),
            (
                0,
                Bullet,
                "`[[the board]] ((LIVE))` but [[the board]] and ((LIVE))",
            ),
        ]);
        assert_eq!(
            page_document(&st, &[], &f),
            "```md\n[[the board]] ((LIVE)) [[November 30th, 2026]] ^^hi^^ #[[a b]]\n```\n\n`[[the board]] ((LIVE))` but [[Atlas|the board]] and [[Ana#^LIVE|x]]\n"
        );
    }

    #[test]
    fn ex_2_a_definition_label_across_lines_stays_text() {
        assert_eq!(
            doc(&[(0, Bullet, "[foo\nbar]: /url")]),
            "\\[foo\nbar]: /url\n"
        );
        assert_eq!(doc(&[(0, Bullet, "[foo\nbar]")]), "[foo\nbar]\n");
    }

    #[test]
    fn ex_2_a_bullet_that_reads_like_a_box_is_not_a_task() {
        assert_eq!(
            doc(&[
                (0, Bullet, "[x] top level is a paragraph"),
                (1, Bullet, "[x] done"),
                (1, Numbered, "[ ] open"),
                (1, Bullet, "[X]"),
                (1, Bullet, "[x]done"),
                (1, Todo, "[x] in a to-do"),
            ]),
            "[x] top level is a paragraph\n- \\[x] done\n1. \\[ ] open\n- \\[X]\n- [x]done\n- [ ] [x] in a to-do\n"
        );
    }

    #[test]
    fn ex_6_a_label_skips_blank_first_lines() {
        assert_eq!(block_label("\n  \r\n**foo** bar"), "foo bar");
    }
}
