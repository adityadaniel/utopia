use crate::inline::is_tag_char;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Frontmatter {
    pub aliases: Vec<String>,
    pub properties: Vec<String>,
}

pub fn split(src: &str) -> (Frontmatter, &str) {
    let none = (Frontmatter::default(), src);
    let Some((first, rest)) = src.split_once('\n') else {
        return none;
    };
    if first.trim_end() != "---" {
        return none;
    }
    let mut at = 0;
    for line in rest.split_inclusive('\n') {
        if matches!(line.trim_end(), "---" | "...") {
            return (read(&rest[..at]), &rest[at + line.len()..]);
        }
        at += line.len();
    }
    none
}

struct Entry<'a> {
    key: String,
    value: &'a str,
    more: Vec<&'a str>,
}

fn key_line(line: &str) -> Option<(String, &str)> {
    if line.starts_with([' ', '\t', '#', '-', '[', '{']) {
        return None;
    }
    let at = line
        .match_indices(':')
        .map(|(i, _)| i)
        .find(|i| line[i + 1..].is_empty() || line[i + 1..].starts_with([' ', '\t']))?;
    let key = scalar(line[..at].trim());
    (!key.is_empty()).then(|| (key, line[at + 1..].trim()))
}

fn read(yaml: &str) -> Frontmatter {
    let mut out = Frontmatter::default();
    let mut entries: Vec<Entry> = Vec::new();
    for line in yaml.lines() {
        match (key_line(line), entries.last_mut()) {
            (Some((key, value)), _) => entries.push(Entry {
                key,
                value,
                more: Vec::new(),
            }),
            (None, Some(entry)) => entry.more.push(line),
            (None, None) if line.trim().is_empty() => {}
            (None, None) => out.properties.push(line.trim().to_string()),
        }
    }
    for mut e in entries {
        while e.more.last().is_some_and(|l| l.trim().is_empty()) {
            e.more.pop();
        }
        let list = list_of(&e);
        match e.key.to_lowercase().as_str() {
            "aliases" | "alias" if list.is_some() => {
                out.aliases.extend(
                    list.unwrap_or_default()
                        .into_iter()
                        .filter(|a| !a.is_empty()),
                );
            }
            "tags" | "tag" if list.is_some() => {
                let tags: Vec<String> = list
                    .unwrap_or_default()
                    .iter()
                    .flat_map(|t| t.split([',', ' ']))
                    .filter(|t| !t.is_empty())
                    .map(tag)
                    .collect();
                out.properties.push(property(&e.key, &tags.join(" ")));
            }
            _ => {
                let value = match list {
                    Some(items) => items.join(", "),
                    None => std::iter::once(e.value)
                        .chain(e.more.iter().copied())
                        .collect::<Vec<_>>()
                        .join("\n"),
                };
                out.properties.push(property(&e.key, &value));
            }
        }
    }
    out
}

fn property(key: &str, value: &str) -> String {
    if value.is_empty() || value.starts_with('\n') {
        format!("{key}::{value}")
    } else {
        format!("{key}:: {value}")
    }
}

fn tag(name: &str) -> String {
    let name = name.trim_start_matches('#');
    if name.chars().all(is_tag_char) && !name.chars().all(|c| c.is_ascii_digit()) {
        format!("#{name}")
    } else {
        format!("#[[{name}]]")
    }
}

fn list_of(e: &Entry) -> Option<Vec<String>> {
    if e.more.is_empty() {
        let flow = e
            .value
            .strip_prefix('[')
            .filter(|v| !v.starts_with('['))
            .and_then(|v| v.strip_suffix(']'));
        return match flow {
            Some(inner) => Some(split_flow(inner)),
            None if e.value.starts_with(['|', '>', '{', '&', '*', '!']) => None,
            None => Some(vec![scalar(e.value)]),
        };
    }
    if !e.value.is_empty() {
        return None;
    }
    e.more
        .iter()
        .map(|l| {
            let item = l.trim().strip_prefix('-')?;
            let text = item.trim();
            let quoted = text.starts_with(['"', '\'']);
            let plain = item.is_empty() || item.starts_with([' ', '\t']);
            (plain && (quoted || key_line(text).is_none())).then(|| scalar(text))
        })
        .collect()
}

fn split_flow(inner: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut quote: Option<char> = None;
    let mut start = 0;
    for (i, c) in inner.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (None, '"' | '\'') if inner[start..i].trim().is_empty() => quote = Some(c),
            (None, ',') => {
                out.push(scalar(inner[start..i].trim()));
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(scalar(inner[start..].trim()));
    out.retain(|s| !s.is_empty());
    out
}

fn scalar(s: &str) -> String {
    if let Some(inner) = quoted(s, '\'') {
        return inner.replace("''", "'");
    }
    let Some(inner) = quoted(s, '"') else {
        return s.to_string();
    };
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('u') => {
                let hex: String = chars.by_ref().take(4).collect();
                let c = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32);
                out.push(c.unwrap_or('\u{fffd}'));
            }
            Some(c) => out.push(c),
            None => out.push('\\'),
        }
    }
    out
}

fn quoted(s: &str, q: char) -> Option<&str> {
    s.strip_prefix(q)
        .and_then(|r| r.strip_suffix(q))
        .filter(|_| s.len() >= 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mi_4_aliases_come_back_as_the_export_quoted_them() {
        let aliases = ["the \"board\": #1", "a\\b", "tab\there", "plain"].map(String::from);
        let md = format!("{}\nbody\n", crate::vault::frontmatter(&aliases));
        let (front, body) = split(&md);
        assert_eq!(front.aliases, aliases);
        assert!(front.properties.is_empty());
        assert_eq!(body, "\nbody\n");
    }

    #[test]
    fn mi_8_every_other_key_becomes_a_property() {
        let (front, body) = split(
            "---\n# note to self\nalias: Short\ntags: [work, area/home, 2026]\nstatus: \"in: progress\"\nurl: https://e.com/a:b\npeople:\n  - Ana\n  - \"[[Bo]]\"\nnested:\n  a: 1\n  b: 2\nempty:\nlong: |\n  one\n  two\n---\nhi",
        );
        assert_eq!(front.aliases, ["Short"]);
        assert_eq!(
            front.properties,
            [
                "# note to self",
                "tags:: #work #[[area/home]] #[[2026]]",
                "status:: in: progress",
                "url:: https://e.com/a:b",
                "people:: Ana, [[Bo]]",
                "nested::\n  a: 1\n  b: 2",
                "empty::",
                "long:: |\n  one\n  two",
            ]
        );
        assert_eq!(body, "hi");
    }

    #[test]
    fn mi_8_a_rule_at_the_top_is_not_frontmatter() {
        let src = "---\nno end\n";
        assert_eq!(split(src), (Frontmatter::default(), src));
    }
}
