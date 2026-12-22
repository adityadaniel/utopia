//! The blocks that reference a page or block, as Linked References and "Referenced by" show
//! them (§7, FR-3.1, FR-3.5), with each block's kind and done state (FR-2.13, PRD §9.2.4).

use std::collections::HashMap;

use rusqlite::Row;
use serde::ser::{Serialize, SerializeStruct, Serializer};
use utopia_core::inline::plain_text;
use utopia_core::{BlockId, BlockKind, PageId};

use crate::{Result, Store};

/// A block's kind from its `block_type` column at `at` and its `heading_level` right after.
pub(crate) fn kind_at(r: &Row<'_>, at: usize) -> rusqlite::Result<BlockKind> {
    Ok(BlockKind::from_parts(
        &r.get::<_, String>(at)?,
        r.get::<_, Option<i64>>(at + 1)?.map(|l| l as u8),
    ))
}

/// One reference edge into a page or block, with what breadcrumbs, ordering and the row's
/// look need.
pub(crate) struct HitRow {
    block: String,
    page: String,
    a0: i64,
    a1: i64,
    text: String,
    updated_at: i64,
    parent: Option<String>,
    position: String,
    kind: BlockKind,
    checked: bool,
}

/// Reads the columns `src_block_id, src_page_id, anchor_start, anchor_end, text,
/// updated_at, parent_id, position, block_type, heading_level, checked`.
pub(crate) fn hit_row(r: &Row<'_>) -> rusqlite::Result<HitRow> {
    Ok(HitRow {
        block: r.get(0)?,
        page: r.get(1)?,
        a0: r.get(2)?,
        a1: r.get(3)?,
        text: r.get(4)?,
        updated_at: r.get(5)?,
        parent: r.get(6)?,
        position: r.get(7)?,
        kind: kind_at(r, 8)?,
        checked: r.get(10)?,
    })
}

/// One referencing block. As JSON its kind is named the way the API names a block's kind:
/// `"kind"` (`"todo"`, `"heading"`, …), `"heading"` (the level, or null) and `"checked"`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefHit {
    pub block: BlockId,
    pub page: PageId,
    pub text: String,
    /// Ancestors of the referencing block, root first: `(id, plain text)`.
    pub breadcrumb: Vec<(BlockId, String)>,
    /// Byte ranges of the matching tokens in `text` (FR-4.9).
    pub anchors: Vec<(usize, usize)>,
    pub updated_at: i64,
    pub kind: BlockKind,
    /// The to-do's done state; false for every other kind.
    pub checked: bool,
    pub(crate) order: String,
}

impl Serialize for RefHit {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        let mut st = s.serialize_struct("RefHit", 9)?;
        st.serialize_field("block", &self.block)?;
        st.serialize_field("page", &self.page)?;
        st.serialize_field("text", &self.text)?;
        st.serialize_field("breadcrumb", &self.breadcrumb)?;
        st.serialize_field("anchors", &self.anchors)?;
        st.serialize_field("updated_at", &self.updated_at)?;
        st.serialize_field("kind", self.kind.type_str())?;
        st.serialize_field("heading", &self.kind.heading_level())?;
        st.serialize_field("checked", &self.checked)?;
        st.end()
    }
}

impl Store {
    pub(crate) fn hits_from(&self, rows: Vec<HitRow>) -> Result<Vec<RefHit>> {
        let mut cache = HashMap::new();
        let mut by_block: Vec<RefHit> = Vec::new();
        let mut index: HashMap<String, usize> = HashMap::new();
        for r in rows {
            if let Some(&i) = index.get(&r.block) {
                by_block[i].anchors.push((r.a0 as usize, r.a1 as usize));
                continue;
            }
            let anc = match &r.parent {
                Some(p) => self.ancestry(&mut cache, p)?,
                None => Vec::new(),
            };
            let order = anc
                .iter()
                .map(|(_, _, p)| p.as_str())
                .chain(std::iter::once(r.position.as_str()))
                .collect::<Vec<_>>()
                .join("/");
            index.insert(r.block.clone(), by_block.len());
            by_block.push(RefHit {
                block: BlockId(r.block),
                page: PageId(r.page),
                text: r.text,
                breadcrumb: anc
                    .into_iter()
                    .map(|(id, t, _)| (BlockId(id), plain_text(&t)))
                    .collect(),
                anchors: vec![(r.a0 as usize, r.a1 as usize)],
                updated_at: r.updated_at,
                kind: r.kind,
                checked: r.checked,
                order,
            });
        }
        Ok(by_block)
    }
}
