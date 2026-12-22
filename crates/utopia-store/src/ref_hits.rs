use std::collections::HashMap;

use rusqlite::Row;
use serde::ser::{Serialize, SerializeStruct, Serializer};
use utopia_core::inline::plain_text;
use utopia_core::{BlockId, BlockKind, PageId};

use crate::{Result, Store};

pub(crate) fn kind_at(r: &Row<'_>, at: usize) -> rusqlite::Result<BlockKind> {
    Ok(BlockKind::from_parts(
        &r.get::<_, String>(at)?,
        r.get::<_, Option<i64>>(at + 1)?.map(|l| l as u8),
    ))
}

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefHit {
    pub block: BlockId,
    pub page: PageId,
    pub text: String,
    pub breadcrumb: Vec<(BlockId, String)>,
    pub anchors: Vec<(usize, usize)>,
    pub updated_at: i64,
    pub kind: BlockKind,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefChild {
    pub block: BlockId,
    pub text: String,
    pub kind: BlockKind,
    pub checked: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RefChildren {
    pub shown: Vec<RefChild>,
    pub total: usize,
}

const SQLITE_NO_LIMIT: i64 = -1;

impl Store {
    pub fn ref_children(
        &self,
        parents: &[BlockId],
        limit: usize,
    ) -> Result<HashMap<BlockId, RefChildren>> {
        self.read_barrier()?;
        let mut out = HashMap::with_capacity(parents.len());
        let mut count = self.conn.prepare_cached(
            "SELECT count(*) FROM block WHERE parent_id=?1 AND deleted_at IS NULL",
        )?;
        let mut rows = self.conn.prepare_cached(
            "SELECT id, text, block_type, heading_level, checked FROM block
             WHERE parent_id=?1 AND deleted_at IS NULL ORDER BY position LIMIT ?2",
        )?;
        let sql_limit: i64 = if limit == usize::MAX {
            SQLITE_NO_LIMIT
        } else {
            limit as i64
        };
        for parent in parents {
            let total: i64 = count.query_row([parent.as_str()], |r| r.get(0))?;
            let shown: Vec<RefChild> = if limit == 0 {
                Vec::new()
            } else {
                rows.query_map(rusqlite::params![parent.as_str(), sql_limit], |r| {
                    Ok(RefChild {
                        block: BlockId(r.get(0)?),
                        text: r.get(1)?,
                        kind: kind_at(r, 2)?,
                        checked: r.get(4)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?
            };
            out.insert(
                parent.clone(),
                RefChildren {
                    shown,
                    total: total as usize,
                },
            );
        }
        Ok(out)
    }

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
