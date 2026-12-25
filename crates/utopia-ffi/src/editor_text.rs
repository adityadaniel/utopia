use utopia_core::complete::{open_brackets, open_tag, LinkKind};
use utopia_core::inline::{self, Inline, Mark};
use utopia_core::title::normalize_title;

use crate::{utf16_len, utf16_to_byte, Graph, Result};

const LONGEST_QUERY: usize = 80;

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum EditorPartKind {
    Text,
    Page,
    Tag,
    Block,
    Link,
    Code,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct EditorPart {
    pub kind: EditorPartKind,
    pub text: String,
    pub target: Option<String>,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub highlight: bool,
    pub start: Option<u32>,
    pub end: Option<u32>,
}

fn walk(src: &str, nodes: &[Inline], marks: &[Mark], out: &mut Vec<EditorPart>) {
    for node in nodes {
        let (kind, text, target) = match node {
            Inline::Emph { mark, children, .. } => {
                walk(src, children, &[marks, &[*mark]].concat(), out);
                continue;
            }
            Inline::Text(t) => (EditorPartKind::Text, t.clone(), None),
            Inline::Code { text, .. } => (EditorPartKind::Code, text.clone(), None),
            Inline::PageRef { title, .. } => {
                (EditorPartKind::Page, title.clone(), Some(title.clone()))
            }
            Inline::Tag { title, .. } => (
                EditorPartKind::Tag,
                format!("#{title}"),
                Some(title.clone()),
            ),
            Inline::BlockRef { uid, .. } | Inline::Embed { uid, .. } => {
                (EditorPartKind::Block, String::new(), Some(uid.clone()))
            }
            Inline::Link { text, url, .. } => (
                EditorPartKind::Link,
                text.clone(),
                inline::is_external_url(url).then(|| url.clone()),
            ),
        };
        let at = |byte: usize| utf16_len(&src[..byte]);
        out.push(EditorPart {
            kind,
            text,
            target,
            bold: marks.contains(&Mark::Bold),
            italic: marks.contains(&Mark::Italic),
            strike: marks.contains(&Mark::Strike),
            highlight: marks.contains(&Mark::Highlight),
            start: node.range().map(|r| at(r.start)),
            end: node.range().map(|r| at(r.end)),
        });
    }
}

#[uniffi::export]
pub fn editor_parts(text: String) -> Vec<EditorPart> {
    let mut out = Vec::new();
    walk(&text, &inline::parse(&text), &[], &mut out);
    out
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct EditorChoice {
    pub title: String,
    pub day: Option<String>,
    pub creates: bool,
    pub insert: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct EditorCompletion {
    pub start: u32,
    pub closes: u32,
    pub query: String,
    pub bare_tag: bool,
    pub choices: Vec<EditorChoice>,
}

#[uniffi::export]
impl Graph {
    pub fn editor_complete(
        &self,
        text: String,
        caret: u32,
        limit: u32,
    ) -> Result<Option<EditorCompletion>> {
        let Some(caret) = utf16_to_byte(&text, caret) else {
            return Ok(None);
        };
        let Some(open) = open_brackets(&text, caret).or_else(|| open_tag(&text, caret)) else {
            return Ok(None);
        };
        let query = open.query.trim();
        if open.query.starts_with(' ') || query.chars().count() > LONGEST_QUERY {
            return Ok(None);
        }
        let link = |title: &str| match open.kind {
            LinkKind::Page => inline::page_link_text(title, false),
            LinkKind::BracketTag => format!("#[[{title}]]"),
            LinkKind::Tag => inline::page_link_text(title, true),
        };
        let limit = limit as usize;
        let choices = self.with(|s| {
            let format = s.date_format().clone();
            let day_choice = |date: chrono::NaiveDate| EditorChoice {
                title: format.format(date),
                day: Some(date.to_string()),
                creates: false,
                insert: if format.is_unambiguous() {
                    link(&format.format(date))
                } else {
                    link(&date.to_string())
                },
            };
            let page_choice = |title: &str| EditorChoice {
                title: title.to_string(),
                day: None,
                creates: false,
                insert: link(title),
            };
            if query.is_empty() {
                return Ok(s
                    .recent_pages(limit)?
                    .into_iter()
                    .map(|p| match p.daily_date {
                        Some(date) => day_choice(date),
                        None => page_choice(&p.title),
                    })
                    .collect());
            }
            let key = normalize_title(query);
            let hits = s.search_titles(query, limit)?;
            let is_exact = |title: &str| normalize_title(title) == key;
            let exact = hits
                .iter()
                .any(|h| is_exact(&h.title) || h.alias.as_deref().is_some_and(is_exact));
            let mut choices = Vec::new();
            for hit in hits {
                let day = s.page_row(&hit.page)?.and_then(|row| row.daily_date);
                choices.push(day.map_or_else(|| page_choice(&hit.title), &day_choice));
            }
            if let Some(date) = utopia_core::date::relative_date(query, s.today()) {
                let day = day_choice(date);
                choices.retain(|c| c.day != day.day);
                choices.insert(usize::from(exact).min(choices.len()), day);
            }
            if !exact && open.kind != LinkKind::Tag {
                choices.push(EditorChoice {
                    creates: true,
                    ..page_choice(query)
                });
            }
            Ok(choices)
        })?;
        Ok(Some(EditorCompletion {
            start: utf16_len(&text[..open.start]),
            closes: if open.kind != LinkKind::Tag && text[caret..].starts_with("]]") {
                2
            } else {
                0
            },
            query: query.to_string(),
            bare_tag: open.kind == LinkKind::Tag,
            choices,
        }))
    }
}
