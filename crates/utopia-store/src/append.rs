use std::collections::HashSet;

use utopia_core::date::{iso, parse_unambiguous_date};
use utopia_core::inline::{extract_refs, heal_tags};
use utopia_core::markdown::OutlineItem;
use utopia_core::text::nfc;
use utopia_core::title::normalize_title;
use utopia_core::{outline, BlockId, BlockKind, Command, PageId};

use crate::project::resolve_page_key;
use crate::{Result, Ship, Store};

impl Store {
    pub fn append_outline(
        &mut self,
        page: &PageId,
        parent: Option<&BlockId>,
        items: &[(usize, String)],
    ) -> Result<Vec<BlockId>> {
        let items: Vec<(usize, String, BlockKind)> = items
            .iter()
            .map(|(depth, text)| (*depth, text.clone(), BlockKind::Bullet))
            .collect();
        self.append_outline_kinds(page, parent, &items)
    }

    pub fn append_outline_kinds(
        &mut self,
        page: &PageId,
        parent: Option<&BlockId>,
        items: &[(usize, String, BlockKind)],
    ) -> Result<Vec<BlockId>> {
        let items: Vec<OutlineItem> = items
            .iter()
            .map(|(depth, text, kind)| OutlineItem {
                depth: *depth,
                text: text.clone(),
                kind: *kind,
                checked: false,
            })
            .collect();
        self.append_outline_items(page, parent, &items)
    }

    pub fn append_outline_items(
        &mut self,
        page: &PageId,
        parent: Option<&BlockId>,
        items: &[OutlineItem],
    ) -> Result<Vec<BlockId>> {
        self.sync_index()?;
        let mut shaped: Vec<(usize, String, BlockKind)> = Vec::with_capacity(items.len());
        for item in items {
            let mut text = nfc(&item.text);
            if let Some(healed) = heal_tags(&text, |p| self.is_live_title(p)) {
                text = healed;
            }
            shaped.push((item.depth, text, item.kind));
        }
        let texts: Vec<(usize, String)> = shaped
            .iter()
            .map(|(depth, text, _)| (*depth, text.clone()))
            .collect();
        let st = self.page_state(page)?;
        let roots = st.live_roots();
        let anchor = match (parent, roots.as_slice()) {
            (None, [only]) if st.block(only).is_some_and(|b| b.text.is_empty()) => {
                (!st.has_live_children(only)).then(|| only.clone())
            }
            _ => None,
        };
        let mut plan = outline::append_outline_kinds(st, parent, anchor.as_ref(), &shaped)?;
        let mut appended: Vec<BlockId> = anchor.into_iter().collect();
        appended.extend(plan.cmds.iter().filter_map(|c| match c {
            Command::InsertBlock { id, .. } => Some(id.clone()),
            _ => None,
        }));
        for (id, item) in appended.iter().zip(items) {
            if item.checked && item.kind == BlockKind::Todo {
                plan.cmds.push(Command::SetBlockKind {
                    id: id.clone(),
                    kind: BlockKind::Todo,
                    checked: true,
                });
            }
        }
        for target in &self.unresolved_page_links(&texts)? {
            self.create_page_with(target, Ship::Later)?;
        }
        self.seal_undo();
        self.execute_plan(page, plan, None)?;
        Ok(appended)
    }

    fn unresolved_page_links(&self, items: &[(usize, String)]) -> Result<Vec<String>> {
        let mut seen: HashSet<String> = HashSet::new();
        let mut out = Vec::new();
        for (_, text) in items {
            for r in extract_refs(text) {
                if !r.is_page_like() {
                    continue;
                }
                let key = normalize_title(&r.target);
                let one_page = match parse_unambiguous_date(&key, &self.date_format) {
                    Some(day) => iso(day),
                    None => key.clone(),
                };
                if !seen.insert(one_page) {
                    continue;
                }
                if resolve_page_key(&self.conn, &key, &self.date_format)?.is_none() {
                    out.push(r.target.clone());
                }
            }
        }
        Ok(out)
    }
}
