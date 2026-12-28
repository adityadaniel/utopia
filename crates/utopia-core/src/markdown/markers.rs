use super::{after_columns, leading_width, OutlineItem};
use crate::command::BlockKind;

const LITERAL_MARKERS: [(&str, BlockKind, bool); 8] = [
    ("[ ] ", BlockKind::Todo, false),
    ("[x] ", BlockKind::Todo, true),
    ("[X] ", BlockKind::Todo, true),
    ("> ", BlockKind::Quote, false),
    ("### ", BlockKind::Heading(3), false),
    ("## ", BlockKind::Heading(2), false),
    ("# ", BlockKind::Heading(1), false),
    ("1. ", BlockKind::Numbered, false),
];

const FENCE: &str = "```";

pub fn literal_marker(text: &str) -> Option<(BlockKind, bool, usize)> {
    LITERAL_MARKERS
        .iter()
        .find(|(marker, _, _)| text.starts_with(marker))
        .map(|(marker, kind, checked)| (*kind, *checked, marker.len()))
}

pub fn typed_marker(before_caret: &str) -> Option<(BlockKind, bool)> {
    literal_marker(before_caret)
        .filter(|(_, _, len)| *len == before_caret.len())
        .map(|(kind, checked, _)| (kind, checked))
}

pub fn same_kind_family(a: BlockKind, b: BlockKind) -> bool {
    matches!((a, b), (BlockKind::Heading(_), BlockKind::Heading(_))) || a == b
}

pub fn stale_marker(text: &str, from: BlockKind, to: BlockKind) -> Option<(bool, usize)> {
    if same_kind_family(from, to) {
        return None;
    }
    literal_marker(text)
        .filter(|(kind, _, _)| same_kind_family(*kind, to))
        .map(|(_, checked, len)| (checked, len))
}

fn strip_bullet(body: &str) -> &str {
    if matches!(body, "-" | "*" | "+") {
        return "";
    }
    ["- ", "* ", "+ "]
        .iter()
        .find_map(|m| body.strip_prefix(m))
        .unwrap_or(body)
}

fn ordered_item(item: &str) -> Option<&str> {
    let digits = item.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 || digits > 9 {
        return None;
    }
    let rest = &item[digits..];
    rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") "))
}

fn heading_item(item: &str) -> Option<(u8, &str)> {
    let hashes = item.bytes().take_while(|b| *b == b'#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let text = item[hashes..].strip_prefix(' ')?;
    Some((hashes.min(3) as u8, text.trim_start()))
}

fn todo_item(item: &str) -> Option<(bool, &str)> {
    [("[ ]", false), ("[x]", true), ("[X]", true)]
        .iter()
        .find_map(|(marker, checked)| {
            let rest = item.strip_prefix(marker)?;
            if rest.is_empty() {
                return Some((*checked, rest));
            }
            rest.strip_prefix(' ').map(|text| (*checked, text))
        })
}

fn line_kind(item: &str) -> (BlockKind, bool, &str) {
    if let Some((checked, text)) = todo_item(item) {
        return (BlockKind::Todo, checked, text);
    }
    if let Some((level, text)) = heading_item(item) {
        return (BlockKind::Heading(level), false, text);
    }
    if let Some(text) = item.strip_prefix("> ") {
        return (BlockKind::Quote, false, text);
    }
    if let Some(text) = ordered_item(item) {
        return (BlockKind::Numbered, false, text);
    }
    (BlockKind::Bullet, false, item)
}

fn opens_fence(item: &str) -> Option<&str> {
    let info = item.strip_prefix(FENCE)?;
    (!info.contains(FENCE)).then(|| info.trim())
}

pub fn marked_line(line: &str) -> Option<OutlineItem> {
    parse_markdown_paste(line)
        .into_iter()
        .next()
        .filter(|item| !matches!(item.kind, BlockKind::Bullet | BlockKind::Code))
}

pub fn parse_markdown_paste(src: &str) -> Vec<OutlineItem> {
    let mut out = Vec::new();
    let mut widths: Vec<usize> = Vec::new();
    let mut lines = src.lines();
    while let Some(line) = lines.next() {
        let body = line.trim();
        if body.is_empty() {
            continue;
        }
        let width = leading_width(line);
        while widths.last().is_some_and(|top| *top > width) {
            widths.pop();
        }
        if widths.last() != Some(&width) {
            widths.push(width);
        }
        let depth = widths.len() - 1;
        let item = strip_bullet(body);
        if let Some(language) = opens_fence(item) {
            let fence_column = width + (body.len() - item.len());
            let mut code: Vec<&str> = Vec::new();
            for code_line in lines.by_ref() {
                if code_line.trim().starts_with(FENCE) {
                    break;
                }
                code.push(after_columns(code_line, fence_column));
            }
            let body = code.join("\n");
            let text = if language.is_empty() {
                body
            } else {
                format!("{language}\n{body}")
            };
            out.push(OutlineItem {
                depth,
                text,
                kind: BlockKind::Code,
                checked: false,
            });
            continue;
        }
        let (kind, checked, text) = line_kind(item);
        out.push(OutlineItem {
            depth,
            text: text.to_string(),
            kind,
            checked,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(depth: usize, text: &str, kind: BlockKind, checked: bool) -> OutlineItem {
        OutlineItem {
            depth,
            text: text.into(),
            kind,
            checked,
        }
    }

    #[test]
    fn fr_2_10_pasted_markdown_gives_block_kinds() {
        let md = "# Title\n## Part\n### Summary\n#### Deep\n- [ ] open\n- [x] done\n  - [X] also\n> said\n1. one\n2) two\n- plain #tag\n#tag first\n";
        assert_eq!(
            parse_markdown_paste(md),
            vec![
                item(0, "Title", BlockKind::Heading(1), false),
                item(0, "Part", BlockKind::Heading(2), false),
                item(0, "Summary", BlockKind::Heading(3), false),
                item(0, "Deep", BlockKind::Heading(3), false),
                item(0, "open", BlockKind::Todo, false),
                item(0, "done", BlockKind::Todo, true),
                item(1, "also", BlockKind::Todo, true),
                item(0, "said", BlockKind::Quote, false),
                item(0, "one", BlockKind::Numbered, false),
                item(0, "two", BlockKind::Numbered, false),
                item(0, "plain #tag", BlockKind::Bullet, false),
                item(0, "#tag first", BlockKind::Bullet, false),
            ]
        );
    }

    #[test]
    fn fr_2_10_plain_lines_keep_one_block_per_line_and_indentation() {
        assert_eq!(
            parse_markdown_paste("x\n  y\nz"),
            vec![
                item(0, "x", BlockKind::Bullet, false),
                item(1, "y", BlockKind::Bullet, false),
                item(0, "z", BlockKind::Bullet, false),
            ]
        );
    }

    #[test]
    fn fr_2_10_a_fenced_code_block_is_one_literal_code_block() {
        let md = "- before\n  - ```rust\n    fn x() {\n\n        # not a heading\n    }\n    ```\n- after\n```\nplain\n```\n";
        assert_eq!(
            parse_markdown_paste(md),
            vec![
                item(0, "before", BlockKind::Bullet, false),
                item(
                    1,
                    "rust\nfn x() {\n\n    # not a heading\n}",
                    BlockKind::Code,
                    false
                ),
                item(0, "after", BlockKind::Bullet, false),
                item(0, "plain", BlockKind::Code, false),
            ]
        );
    }

    #[test]
    fn fr_2_13_typed_marker_is_the_whole_text_before_the_caret() {
        assert_eq!(typed_marker("### "), Some((BlockKind::Heading(3), false)));
        assert_eq!(typed_marker("# "), Some((BlockKind::Heading(1), false)));
        assert_eq!(typed_marker("[x] "), Some((BlockKind::Todo, true)));
        assert_eq!(typed_marker("1. "), Some((BlockKind::Numbered, false)));
        assert_eq!(typed_marker("> "), Some((BlockKind::Quote, false)));
        assert_eq!(typed_marker("#### "), None);
        assert_eq!(typed_marker("#tag "), None);
        assert_eq!(typed_marker("a # "), None);
        assert_eq!(typed_marker("``` "), None);
        assert_eq!(typed_marker("2. "), None);
    }

    #[test]
    fn fr_2_20_choosing_a_kind_finds_the_stale_marker_of_that_kind() {
        let h3 = BlockKind::Heading(3);
        assert_eq!(
            stale_marker("### Summary", BlockKind::Bullet, h3),
            Some((false, 4))
        );
        assert_eq!(
            stale_marker("## Summary", BlockKind::Bullet, h3),
            Some((false, 3))
        );
        assert_eq!(stale_marker("### Summary", BlockKind::Heading(2), h3), None);
        assert_eq!(stale_marker("> Summary", BlockKind::Bullet, h3), None);
        assert_eq!(
            stale_marker("[x] call", BlockKind::Bullet, BlockKind::Todo),
            Some((true, 4))
        );
        assert_eq!(
            stale_marker("### Summary", BlockKind::Bullet, BlockKind::Bullet),
            None
        );
    }
}
