pub(crate) fn is_thematic_break(rest: &str) -> bool {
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

fn is_anchor_id(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn anchor_at(line: &str) -> Option<usize> {
    let at = line.rfind([' ', '\t']).map_or(0, |i| i + 1);
    line[at..]
        .strip_prefix('^')
        .is_some_and(is_anchor_id)
        .then_some(at)
}

pub fn escape_anchor(line: &str) -> String {
    match anchor_at(line) {
        Some(at) => format!("{}\\{}", &line[..at], &line[at..]),
        None => line.to_string(),
    }
}

pub fn split_anchor(line: &str) -> Option<(&str, &str)> {
    let at = anchor_at(line)?;
    Some((line[..at].trim_end_matches([' ', '\t']), &line[at + 1..]))
}

pub(crate) fn opens_label<S: AsRef<str>>(line: &str, later: &[S]) -> bool {
    line.starts_with('[') && !line.contains(']') && later.iter().any(|l| l.as_ref().contains("]:"))
}

pub(crate) fn looks_checked(line: &str) -> bool {
    ["[ ]", "[x]", "[X]"].iter().any(|b| {
        line.strip_prefix(b)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '\t']))
    })
}

fn without_byte(s: &str, at: usize) -> String {
    format!("{}{}", &s[..at], &s[at + 1..])
}

fn unescape_start(line: &str, later: &[String], in_list: bool) -> Option<String> {
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    if line.as_bytes().get(digits) != Some(&b'\\') {
        return None;
    }
    let plain = without_byte(line, digits);
    let again = if opens_label(&plain, later) || (in_list && looks_checked(&plain)) {
        format!("\\{plain}")
    } else {
        escape_line(&plain)
    };
    (again == line).then_some(plain)
}

fn unescape_anchor(line: &str) -> Option<String> {
    let at = line.rfind("\\^")?;
    let plain = without_byte(line, at);
    (escape_anchor(&plain) == line).then_some(plain)
}

pub fn unescape_lines(lines: &[String], first_in_list: bool) -> Vec<String> {
    lines
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let l = unescape_start(l, &lines[i + 1..], first_in_list && i == 0)
                .unwrap_or_else(|| l.clone());
            unescape_anchor(&l).unwrap_or(l)
        })
        .collect()
}

pub fn unescape_heading(line: &str) -> String {
    let kept = line.trim_end_matches('#');
    let open = kept.trim_end_matches([' ', '\t']);
    let line = if kept.is_empty() || kept.ends_with([' ', '\t']) {
        open
    } else {
        line
    };
    let kept = line.trim_end_matches('#');
    let escaped = kept.len() < line.len()
        && kept
            .strip_suffix('\\')
            .is_some_and(|k| k.is_empty() || k.ends_with([' ', '\t']));
    let line = if escaped {
        without_byte(line, kept.len() - 1)
    } else {
        line.to_string()
    };
    unescape_anchor(&line).unwrap_or(line)
}

const MAX_NAME_CHARS: usize = 120;

pub fn sanitize_name(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '#' | '^' | '[' | ']' => '-',
            c if c.is_control() => '-',
            c => c,
        })
        .collect();
    let open = |c: char| c == '.' || c.is_whitespace();
    let cut: String = s
        .trim()
        .trim_start_matches(open)
        .chars()
        .take(MAX_NAME_CHARS)
        .collect();
    let s = cut.trim_end_matches(open);
    if s.is_empty() {
        "untitled".into()
    } else {
        s.to_string()
    }
}

pub fn names_file(title: &str, file: &str) -> bool {
    let base = sanitize_name(title);
    file.strip_prefix(base.as_str()).is_some_and(|rest| {
        rest.is_empty()
            || rest
                .strip_prefix(" (")
                .and_then(|r| r.strip_suffix(')'))
                .and_then(|n| n.parse::<usize>().ok())
                .is_some_and(|n| n >= 2)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mi_5_an_escape_comes_off_only_where_the_export_puts_it() {
        for plain in [
            "# x",
            "> q",
            "- a",
            "-",
            "---",
            "===",
            "```",
            "12. x",
            "3) x",
            "[1]: https://e.com",
            "<details>",
            "|:-|-:|",
            "area in m ^2",
            "^abc",
            "- a ^b",
            "plain",
        ] {
            let line = escape_line(&escape_anchor(plain));
            assert_eq!(unescape_lines(&[line], false), [plain]);
        }
        for kept in ["\\x", "a \\- b", "\\#tag", "\\*not bold\\*", "\\[[Ana]]"] {
            assert_eq!(unescape_lines(&[kept.to_string()], false), [kept]);
        }
        assert_eq!(unescape_lines(&["\\[ ] x".to_string()], true), ["[ ] x"]);
        assert_eq!(unescape_lines(&["\\[ ] x".to_string()], false), ["\\[ ] x"]);
        let label = ["\\[foo".to_string(), "bar]: /url".to_string()];
        assert_eq!(unescape_lines(&label, false), ["[foo", "bar]: /url"]);
    }

    #[test]
    fn mi_5_a_heading_loses_its_closing_hashes_and_keeps_escaped_ones() {
        assert_eq!(unescape_heading("Issue \\#"), "Issue #");
        assert_eq!(unescape_heading("\\##"), "##");
        assert_eq!(unescape_heading("Title ##"), "Title");
        assert_eq!(unescape_heading("C#"), "C#");
    }

    #[test]
    fn ex_3_no_character_obsidian_refuses_survives() {
        assert_eq!(sanitize_name("a/b:c"), "a-b-c");
        assert_eq!(sanitize_name("..hidden"), "hidden");
        assert_eq!(sanitize_name("   "), "untitled");
        assert_eq!(
            sanitize_name("Q&A? #1 ^x [[y]] a|b"),
            "Q&A- -1 -x --y-- a-b"
        );
        assert_eq!(sanitize_name("Mr. "), "Mr");
        assert_eq!(sanitize_name("..."), "untitled");
        for odd in [". foo", "a. .", &format!("{}. b", "n".repeat(118))] {
            let once = sanitize_name(odd);
            assert_eq!(sanitize_name(&once), once, "{odd:?}");
        }
    }

    #[test]
    fn mi_4_a_title_is_known_by_the_file_name_it_makes() {
        assert!(names_file("Q&A?", "Q&A-"));
        assert!(names_file("Q&A*", "Q&A- (2)"));
        assert!(!names_file("Q&A*", "Q&A- (1)"));
        assert!(!names_file("the board", "Atlas Launch"));
    }
}
