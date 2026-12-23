use super::{move_to, Plan};
use crate::error::DomainError;
use crate::ids::BlockId;
use crate::tree::PageState;

pub const MAX_DROP_DEPTH: usize = 12;

pub fn drop_lands_too_deep(base: usize, subtree_height: usize) -> bool {
    base + subtree_height >= MAX_DROP_DEPTH
}

pub fn drop_to(
    st: &PageState,
    id: &BlockId,
    parent: Option<&BlockId>,
    after: Option<&BlockId>,
) -> Result<Plan, DomainError> {
    let plan = move_to(st, id, parent, after)?;
    let base = parent.map_or(0, |p| st.depth(p) + 1);
    let own = st.depth(id);
    let height = st
        .subtree(id, true)
        .iter()
        .map(|b| st.depth(b) - own)
        .max()
        .unwrap_or(0);
    if drop_lands_too_deep(base, height) {
        return Err(DomainError::TooDeep);
    }
    Ok(plan)
}
