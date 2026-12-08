use utopia_core::{outline, BlockId, BlockKind};

use crate::{page_view, FfiError, Graph, OutlineLine, PageView, Result};

pub(crate) fn shape(lines: Vec<OutlineLine>) -> Result<Vec<(usize, String, BlockKind)>> {
    let mut shaped: Vec<(usize, String, BlockKind)> = Vec::new();
    for line in lines {
        let text = line.text.trim();
        if text.is_empty() {
            continue;
        }
        let depth = match shaped.last() {
            None => 0,
            Some((d, _, _)) => (line.depth as usize).min(d + 1),
        };
        if depth >= outline::MAX_DROP_DEPTH {
            return Err(FfiError::Invalid {
                msg: format!(
                    "a line can be at most {} levels deep",
                    outline::MAX_DROP_DEPTH - 1
                ),
            });
        }
        let kind = if line.todo {
            BlockKind::Todo
        } else {
            BlockKind::Bullet
        };
        shaped.push((depth, text.to_string(), kind));
    }
    if shaped.is_empty() {
        return Err(FfiError::Invalid {
            msg: "the draft has no text".into(),
        });
    }
    Ok(shaped)
}

#[uniffi::export]
impl Graph {
    pub fn append_children(&self, block_id: String, lines: Vec<OutlineLine>) -> Result<PageView> {
        let shaped = shape(lines)?;
        self.with(|s| {
            let block = BlockId(block_id);
            let row = s
                .block_row(&block)?
                .filter(|row| row.deleted_at.is_none())
                .ok_or_else(|| FfiError::NotFound {
                    msg: format!("block {block}"),
                })?;
            s.seal_undo();
            s.append_outline_kinds(&row.page_id, Some(&block), &shaped)?;
            s.flush()?;
            page_view(s, &row.page_id)
        })
    }
}
