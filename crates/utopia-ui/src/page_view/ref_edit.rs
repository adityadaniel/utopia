use std::borrow::Cow;

use gpui::{prelude::*, Context, Window};
use utopia_core::{BlockId, PageId};
use utopia_store::{LinkedRefs, PageRow, RefChild, RefGroup, RefHit};

use super::model::{Invalidation, Item};
use super::PageView;
use crate::editor::{EditTarget, EditorEvent};
use crate::reference::{InPlace, RefSpot};

#[derive(Debug, Clone)]
pub(super) struct RefEdit {
    pub(super) panel: PageId,
    pub(super) page: PageId,
    pub(super) hit: BlockId,
    pub(super) block: BlockId,
    kept: Option<Kept>,
}

#[derive(Debug, Clone)]
struct Kept {
    group: PageRow,
    group_ix: usize,
    after: Option<BlockId>,
    hit: RefHit,
}

fn kept_of(refs: &LinkedRefs, hit: &BlockId) -> Option<Kept> {
    refs.groups.iter().enumerate().find_map(|(group_ix, g)| {
        let at = g.hits.iter().position(|h| &h.block == hit)?;
        Some(Kept {
            group: g.page.clone(),
            group_ix,
            after: at.checked_sub(1).map(|i| g.hits[i].block.clone()),
            hit: g.hits[at].clone(),
        })
    })
}

pub(super) fn allowed_in_reference(event: &EditorEvent) -> bool {
    matches!(
        event,
        EditorEvent::Restore(_)
            | EditorEvent::Switched { .. }
            | EditorEvent::Blurred
            | EditorEvent::VimChanged
            | EditorEvent::YankBlocks { .. }
            | EditorEvent::ExtractRequested
            | EditorEvent::ZoomIn
    )
}

impl PageView {
    pub fn shown_references(&self) -> Vec<BlockId> {
        self.items
            .iter()
            .filter_map(|i| match i {
                Item::Hit { hit, .. } => Some(hit.block.clone()),
                _ => None,
            })
            .collect()
    }

    pub(super) fn edit_reference_at(
        &mut self,
        spot: RefSpot,
        caret: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let panel = match self.items.get(spot.ix) {
            Some(Item::Hit { panel, hit, .. }) if hit.block == spot.hit => Some(panel.clone()),
            _ => self.items.iter().find_map(|i| match i {
                Item::Hit { panel, hit, .. } if hit.block == spot.hit => Some(panel.clone()),
                _ => None,
            }),
        };
        let Some(panel) = panel else {
            return;
        };
        let kept = self
            .ref_edit
            .take()
            .filter(|r| r.panel == panel && r.hit == spot.hit)
            .and_then(|r| r.kept)
            .or_else(|| {
                let refs = match self.journal() {
                    Some(j) => j.refs.get(&panel)?,
                    None => &self.refs,
                };
                kept_of(refs, &spot.hit)
            });
        let edit = RefEdit {
            panel,
            page: spot.page,
            hit: spot.hit,
            block: spot.block,
            kept,
        };
        self.editor.update(cx, |e, cx| e.vim_click_entry(cx));
        self.edit_in_reference(edit, caret, window, cx);
    }

    pub(super) fn edit_in_reference(
        &mut self,
        edit: RefEdit,
        caret: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clear_block_selection(cx);
        let composing = self.editor.read(cx).composing();
        let previous = self.property_edit.take();
        self.rebuild_if_dirty(cx);
        let host = cx.entity_id();
        let target = EditTarget {
            host,
            page: edit.page.clone(),
            block: edit.block.clone(),
            property: false,
        };
        self.editor
            .update(cx, |e, cx| e.begin(target, caret, None, window, cx));
        if let Some(old) = previous {
            if !composing {
                self.finish_property_block(old, cx);
            }
        }
        let started = self
            .editor
            .read(cx)
            .is_editing(host, &edit.page, &edit.block);
        self.ref_edit = started.then_some(edit);
        self.splice_items(self.items.len(), cx);
        cx.notify();
    }

    pub(super) fn reference_edit_for(&self, page: &PageId, block: &BlockId) -> Option<RefEdit> {
        self.ref_edit
            .as_ref()
            .filter(|r| &r.page == page && &r.block == block)
            .cloned()
    }

    pub(super) fn edits_in_reference(&self, block: &BlockId) -> bool {
        self.ref_edit.as_ref().is_some_and(|r| &r.block == block)
    }

    pub(super) fn drop_reference_edit(&mut self) {
        if self.ref_edit.take().is_some() {
            self.cycle.invalidate(Invalidation::rows());
        }
    }

    pub(super) fn drop_stale_reference_edit(&mut self, cx: &mut Context<Self>) {
        let host = cx.entity_id();
        let editor = self.editor.read(cx);
        let stale = self
            .ref_edit
            .as_ref()
            .is_some_and(|r| !editor.is_editing(host, &r.page, &r.block));
        if stale {
            self.ref_edit = None;
            self.cycle.invalidate(Invalidation::rows());
        }
    }

    pub(super) fn hit_is_edited(
        &self,
        panel: &PageId,
        hit: &RefHit,
        host: gpui::EntityId,
        editor: &crate::editor::BlockEditor,
    ) -> bool {
        self.ref_edit.as_ref().is_some_and(|r| {
            &r.panel == panel && r.hit == hit.block && editor.is_editing(host, &r.page, &r.block)
        })
    }

    pub(super) fn in_place(
        &self,
        panel: &PageId,
        hit: &RefHit,
        children: &[RefChild],
        cx: &mut Context<Self>,
    ) -> Option<InPlace> {
        let edit = self.ref_edit.as_ref()?;
        if &edit.panel != panel || edit.hit != hit.block {
            return None;
        }
        if !self
            .editor
            .read(cx)
            .is_editing(cx.entity_id(), &edit.page, &edit.block)
        {
            return None;
        }
        let child = if edit.block == hit.block {
            None
        } else {
            Some(children.iter().position(|c| c.block == edit.block)?)
        };
        Some(InPlace {
            child,
            editor: self.editor.clone().into_any_element(),
        })
    }

    pub(super) fn keep_pinned<'a>(
        &mut self,
        panel: &PageId,
        refs: &'a LinkedRefs,
    ) -> Cow<'a, LinkedRefs> {
        let Some(edit) = self.ref_edit.as_mut().filter(|r| &r.panel == panel) else {
            return Cow::Borrowed(refs);
        };
        if let Some(kept) = kept_of(refs, &edit.hit) {
            edit.kept = Some(kept);
            return Cow::Borrowed(refs);
        }
        let Some(kept) = &edit.kept else {
            return Cow::Borrowed(refs);
        };
        let mut out = refs.clone();
        match out.groups.iter_mut().find(|g| g.page.id == kept.group.id) {
            Some(g) => {
                let at = kept
                    .after
                    .as_ref()
                    .and_then(|a| g.hits.iter().position(|h| &h.block == a))
                    .map_or(0, |i| i + 1);
                g.hits.insert(at, kept.hit.clone());
            }
            None => out.groups.insert(
                kept.group_ix.min(out.groups.len()),
                RefGroup {
                    page: kept.group.clone(),
                    hits: vec![kept.hit.clone()],
                },
            ),
        }
        out.total += 1;
        Cow::Owned(out)
    }
}
