use crate::inline::is_tag_char;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkKind {
    Page,
    BracketTag,
    Tag,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenLink {
    pub kind: LinkKind,
    pub start: usize,
    pub query: String,
}

pub fn open_brackets(text: &str, cursor: usize) -> Option<OpenLink> {
    let (before, after) = (text.get(..cursor)?, text.get(cursor..)?);
    let i = before.rfind("[[")?;
    let query = &before[i + 2..];
    let in_closer = query.ends_with(']') && after.starts_with(']');
    if query.contains("]]") || query.contains('\n') || in_closer {
        return None;
    }
    let (kind, start) = if before[..i].ends_with('#') {
        (LinkKind::BracketTag, i - 1)
    } else {
        (LinkKind::Page, i)
    };
    Some(OpenLink {
        kind,
        start,
        query: query.to_string(),
    })
}

pub fn open_tag(text: &str, cursor: usize) -> Option<OpenLink> {
    let before = text.get(..cursor)?;
    let start = before.rfind('#')?;
    let query = &before[start + 1..];
    let boundary = before[..start]
        .chars()
        .next_back()
        .is_none_or(|c| !c.is_alphanumeric() && c != '#');
    (boundary && query.chars().all(is_tag_char)).then(|| OpenLink {
        kind: LinkKind::Tag,
        start,
        query: query.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_2_17_an_open_link_is_found_at_the_caret() {
        let brackets = |t: &str| open_brackets(t, t.len()).map(|o| (o.kind, o.start, o.query));
        assert_eq!(
            brackets("see [[Alp"),
            Some((LinkKind::Page, 4, "Alp".into()))
        );
        assert_eq!(
            brackets("#[[Modern R"),
            Some((LinkKind::BracketTag, 0, "Modern R".into()))
        );
        assert_eq!(brackets("[[A]] done"), None);
        assert_eq!(brackets("no link"), None);
        assert_eq!(open_brackets("[[Alpha]]", 8), None);
        let tag = |t: &str| open_tag(t, t.len()).map(|o| (o.start, o.query));
        assert_eq!(tag("x #min"), Some((2, "min".into())));
        assert_eq!(tag("C#"), None);
        assert_eq!(tag("#a b"), None);
    }
}
