use utopia_core::PageId;
use utopia_store::{RefQuery, RefSort};

use crate::{kind_name, Graph, Result};

/// One block that links to a page, as the phone lists it under Linked References.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct RefView {
    pub page_id: String,
    pub page_title: String,
    pub block_id: String,
    pub text: String,
    /// `bullet`, `numbered`, `todo`, `quote`, `code` or `heading` (FR-2.13).
    pub kind: String,
    /// The level of a heading; 0 for every other kind.
    pub heading_level: u32,
    /// Whether a to-do is done.
    pub checked: bool,
}

#[uniffi::export]
impl Graph {
    /// Linked References of a page, newest source pages first.
    pub fn backlinks(&self, page_id: String) -> Result<Vec<RefView>> {
        self.with(|s| {
            let page = PageId(page_id);
            let refs = s.linked_references(
                &page,
                &RefQuery {
                    sort: RefSort::Recency,
                    ..Default::default()
                },
            )?;
            Ok(refs
                .groups
                .into_iter()
                .flat_map(|g| {
                    let title = g.page.title.clone();
                    let pid = g.page.id.as_str().to_string();
                    g.hits.into_iter().map(move |h| {
                        let (kind, heading_level) = kind_name(h.kind);
                        RefView {
                            page_id: pid.clone(),
                            page_title: title.clone(),
                            block_id: h.block.as_str().to_string(),
                            text: utopia_core::inline::plain_text(&h.text),
                            kind: kind.to_string(),
                            heading_level,
                            checked: h.checked,
                        }
                    })
                })
                .collect())
        })
    }
}

#[cfg(test)]
mod tests {
    use utopia_core::{outline, BlockKind};

    use crate::Graph;

    #[test]
    fn fr_2_13_backlinks_carry_kind_and_done_state() {
        let g = Graph::in_memory().unwrap();
        let (target, todo, heading) = g
            .with(|s| {
                let target = s.create_page("Dana")?;
                let src = s.create_page("Plans")?;
                let mut ids = Vec::new();
                for (text, kind, checked) in [
                    ("call [[Dana]]", BlockKind::Todo, true),
                    ("About [[Dana]]", BlockKind::Heading(2), false),
                ] {
                    let plan = outline::append_block(s.page_state(&src)?, None);
                    let id = s.execute_plan(&src, plan, None)?.expect("a block").block;
                    s.set_block_text(&src, &id, text, None, None)?;
                    s.commit_block(&src, &id)?;
                    s.set_block_kind(&src, &id, kind, checked)?;
                    ids.push(id);
                }
                s.flush()?;
                Ok((target, ids[0].clone(), ids[1].clone()))
            })
            .unwrap();

        let refs = g.backlinks(target.as_str().to_string()).unwrap();
        let of = |id: &utopia_core::BlockId| {
            let r = refs.iter().find(|r| r.block_id == id.as_str()).unwrap();
            (r.kind.as_str(), r.heading_level, r.checked)
        };
        assert_eq!(of(&todo), ("todo", 0, true));
        assert_eq!(of(&heading), ("heading", 2, false));
    }
}
