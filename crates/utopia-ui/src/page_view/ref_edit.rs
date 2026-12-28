use std::borrow::Cow;

use gpui::{prelude::*, px, Context, Pixels, Window};
use utopia_core::outline::{self, Focus, Plan};
use utopia_core::{BlockId, Command, DomainError, PageId, PageState};
use utopia_store::{LinkedRefs, PageRow, RefChild, RefChildren, RefGroup, RefHit};

use super::model::{Invalidation, Item};
use super::PageView;
use crate::editor::{EditTarget, EditorEvent};
use crate::field::Goal;
use crate::reference::{InPlace, RefSpot};

#[derive(Debug, Clone)]
pub(super) struct RefEdit {
    pub(super) panel: PageId,
    pub(super) page: PageId,
    pub(super) hit: BlockId,
    pub(super) block: BlockId,
    kept: Option<Kept>,
}

impl RefEdit {
    fn with_block(&self, block: BlockId) -> RefEdit {
        RefEdit {
            block,
            ..self.clone()
        }
    }

    fn on_child(&self) -> bool {
        self.block != self.hit
    }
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

fn split_into_first_child(
    st: &PageState,
    hit: &BlockId,
    caret: usize,
) -> Result<Plan, DomainError> {
    let len = st
        .block(hit)
        .ok_or_else(|| DomainError::BlockNotFound(hit.clone()))?
        .text
        .len();
    let at = if caret == 0 { len } else { caret };
    let mut plan = outline::split_block(st, hit, at, false)?;
    for cmd in &mut plan.cmds {
        if let Command::InsertBlock { parent, after, .. } = cmd {
            *parent = Some(hit.clone());
            *after = None;
        }
    }
    Ok(plan)
}

fn line_above(st: &PageState, edit: &RefEdit) -> Focus {
    let block = st
        .prev_sibling(&edit.block, true)
        .unwrap_or_else(|| edit.hit.clone());
    let offset = st.block(&block).map_or(0, |b| b.text.len());
    Focus { block, offset }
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

    pub fn reference_rows(&self) -> Vec<(usize, BlockId, Vec<BlockId>)> {
        self.items
            .iter()
            .enumerate()
            .filter_map(|(ix, i)| match i {
                Item::Hit { hit, children, .. } => Some((
                    ix,
                    hit.block.clone(),
                    children.iter().map(|c| c.block.clone()).collect(),
                )),
                _ => None,
            })
            .collect()
    }

    pub fn edit_shown_reference(
        &mut self,
        hit: &BlockId,
        caret: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let spot = self.items.iter().enumerate().find_map(|(ix, i)| match i {
            Item::Hit { hit: h, .. } if &h.block == hit => Some(RefSpot {
                ix,
                page: h.page.clone(),
                hit: hit.clone(),
                block: hit.clone(),
            }),
            _ => None,
        });
        let Some(spot) = spot else {
            return false;
        };
        self.edit_reference_at(spot, caret, window, cx);
        self.ref_edit.as_ref().is_some_and(|r| &r.hit == hit)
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
        let edit = self.reference_edit(panel, spot.page, spot.hit, spot.block);
        self.editor.update(cx, |e, cx| e.vim_click_entry(cx));
        self.edit_in_reference(edit, caret, None, window, cx);
    }

    fn reference_edit(
        &mut self,
        panel: PageId,
        page: PageId,
        hit: BlockId,
        block: BlockId,
    ) -> RefEdit {
        let kept = self
            .ref_edit
            .take()
            .filter(|r| r.panel == panel && r.hit == hit)
            .and_then(|r| r.kept)
            .or_else(|| {
                let refs = match self.journal() {
                    Some(j) => j.refs.get(&panel)?,
                    None => &self.refs,
                };
                kept_of(refs, &hit)
            });
        RefEdit {
            panel,
            page,
            hit,
            block,
            kept,
        }
    }

    pub(super) fn edit_in_reference(
        &mut self,
        edit: RefEdit,
        caret: Option<usize>,
        goal: Option<Goal>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clear_block_selection(cx);
        let composing = self.editor.read(cx).composing();
        let previous = self.property_edit.take();
        let host = cx.entity_id();
        let target = EditTarget {
            host,
            page: edit.page.clone(),
            block: edit.block.clone(),
            property: false,
        };
        self.editor
            .update(cx, |e, cx| e.begin(target, caret, goal, window, cx));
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
        self.vanished_ref_edit = None;
        self.rebuild_if_dirty(cx);
        self.splice_items(self.items.len(), cx);
        cx.notify();
    }

    pub(super) fn continue_in_reference(
        &mut self,
        edit: RefEdit,
        caret: Option<usize>,
        goal: Option<Goal>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.expanded_children.contains(&edit.hit) || !self.shows_in_reference(&edit) {
            self.pin_reference_children(&edit, cx);
        }
        self.edit_in_reference(edit, caret, goal, window, cx);
    }

    pub(super) fn reference_edit_for(
        &mut self,
        page: &PageId,
        block: &BlockId,
        cx: &mut Context<Self>,
    ) -> Option<RefEdit> {
        let edit = self
            .ref_edit
            .clone()
            .or_else(|| self.vanished_ref_edit.take())
            .filter(|r| &r.page == page)?;
        if &edit.block == block {
            return Some(edit);
        }
        let next = edit.with_block(block.clone());
        if block == &edit.hit {
            return Some(next);
        }
        let child = self.app.update(cx, |app, _| {
            app.store
                .page_state(page)
                .ok()
                .and_then(|st| st.parent_of(block))
        });
        (child.as_ref() == Some(&edit.hit)).then_some(next)
    }

    fn shows_in_reference(&self, edit: &RefEdit) -> bool {
        self.items.iter().any(|i| match i {
            Item::Hit {
                panel,
                hit,
                children,
                ..
            } => {
                panel == &edit.panel
                    && hit.block == edit.hit
                    && (edit.block == edit.hit || children.iter().any(|c| c.block == edit.block))
            }
            _ => false,
        })
    }

    pub(super) fn note_change(&mut self, e: &crate::app_state::Changed) -> bool {
        let typed_in_edit = e.local
            && !e.pages.is_empty()
            && self
                .ref_edit
                .as_ref()
                .is_some_and(|r| e.pages.iter().all(|p| p == &r.page));
        if !typed_in_edit {
            self.changed_beyond_ref_edit = true;
        }
        typed_in_edit
    }

    fn index_caught_up(&self, cx: &mut Context<Self>) -> bool {
        let store = &self.app.read(cx).store;
        !store.has_pending() && store.write_ticket().is_done()
    }

    pub(super) fn refs_read_from_index(&mut self, cx: &mut Context<Self>) {
        #[cfg(debug_assertions)]
        {
            self.refs_queries += 1;
        }
        self.refs_behind = false;
        if self.index_caught_up(cx) {
            self.changed_beyond_ref_edit = false;
        }
    }

    pub(super) fn only_the_edited_reference_changed(&self) -> bool {
        if self.changed_beyond_ref_edit {
            return false;
        }
        self.ref_edit.is_some() && !self.unlinked_open
    }

    pub(super) fn follow_edited_reference(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = self.ref_edit.clone() else {
            return;
        };
        self.refs_behind = true;
        let text = self.app.update(cx, |app, _| {
            app.store
                .page_state(&edit.page)
                .ok()
                .and_then(|st| st.block(&edit.block).map(|b| b.text.clone()))
        });
        let Some(text) = text else {
            return;
        };
        for item in &mut self.items {
            let Item::Hit {
                panel,
                hit,
                children,
                ..
            } = item
            else {
                continue;
            };
            if panel != &edit.panel || hit.block != edit.hit {
                continue;
            }
            if edit.block == hit.block {
                hit.text = text.clone();
            } else if let Some(c) = children.iter_mut().find(|c| c.block == edit.block) {
                c.text = text.clone();
            }
        }
    }

    pub(super) fn catch_up_after_reference_edit(&mut self, cx: &mut Context<Self>) {
        if self.refs_behind && self.ref_edit.is_none() {
            self.cycle
                .invalidate(Invalidation::refs() | Invalidation::unlinked());
            self.rebuild(cx);
            cx.notify();
        }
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
        let idle = editor.target().is_none();
        let stale = self
            .ref_edit
            .as_ref()
            .is_some_and(|r| !editor.is_editing(host, &r.page, &r.block));
        if !stale {
            return;
        }
        let edit = self.ref_edit.take();
        self.cycle.invalidate(Invalidation::rows());
        let vanished = edit.filter(|r| {
            idle && self.app.update(cx, |app, _| {
                app.store
                    .page_state(&r.page)
                    .is_ok_and(|st| !st.is_live(&r.block))
            })
        });
        if vanished.is_some() {
            self.vanished_ref_edit = vanished;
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

    pub(super) fn on_reference_key(
        &mut self,
        edit: RefEdit,
        event: &EditorEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            EditorEvent::Split { caret } => {
                let caret = *caret;
                self.run_in_reference(edit.clone(), window, cx, move |st| {
                    if edit.on_child() {
                        let empty = st.block(&edit.block).is_some_and(|b| b.text.is_empty());
                        if empty {
                            return outline::insert_below(st, &edit.block);
                        }
                        return outline::split_block(st, &edit.block, caret, true);
                    }
                    split_into_first_child(st, &edit.hit, caret)
                });
            }
            EditorEvent::Navigate { up, x, count } => {
                self.step_in_panel(edit, *up, x.unwrap_or(px(0.)), (*count).max(1), window, cx)
            }
            _ if !edit.on_child() => {}
            EditorEvent::MoveBlock { up } => {
                let up = *up;
                self.run_in_reference(edit.clone(), window, cx, move |st| {
                    if up {
                        st.prev_sibling(&edit.block, true)
                            .ok_or(DomainError::NoOp)?;
                        outline::move_up(st, &edit.block)
                    } else {
                        st.next_sibling(&edit.block, true)
                            .ok_or(DomainError::NoOp)?;
                        outline::move_down(st, &edit.block)
                    }
                });
            }
            EditorEvent::MergeBackward => {
                let now = self.app.read(cx).store.now();
                self.run_in_reference(edit.clone(), window, cx, move |st| {
                    let zoom = st.parent_of(&edit.hit);
                    let only_the_hit_open = |b: &BlockId| b != &edit.hit;
                    outline::merge_into_previous(
                        st,
                        &edit.block,
                        zoom.as_ref(),
                        &only_the_hit_open,
                        now,
                    )
                });
            }
            EditorEvent::InsertAbove => {
                self.run_in_reference(edit.clone(), window, cx, move |st| {
                    outline::insert_above(st, &edit.block)
                });
            }
            EditorEvent::DeleteBlock => {
                let now = self.app.read(cx).store.now();
                self.run_in_reference(edit.clone(), window, cx, move |st| {
                    let mut plan = outline::delete_subtree(st, &edit.block, now)?;
                    plan.focus = Some(line_above(st, &edit));
                    Ok(plan)
                });
            }
            _ => {}
        }
    }

    fn step_in_panel(
        &mut self,
        edit: RefEdit,
        up: bool,
        x: Pixels,
        count: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let lines: Vec<(usize, PageId, BlockId, BlockId)> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(ix, i)| match i {
                Item::Hit {
                    panel,
                    hit,
                    children,
                    ..
                } if panel == &edit.panel => Some((ix, hit, children)),
                _ => None,
            })
            .flat_map(|(ix, hit, children)| {
                std::iter::once(hit.block.clone())
                    .chain(children.iter().map(|c| c.block.clone()))
                    .map(move |b| (ix, hit.page.clone(), hit.block.clone(), b))
            })
            .collect();
        let Some(at) = lines
            .iter()
            .position(|l| l.2 == edit.hit && l.3 == edit.block)
        else {
            return;
        };
        let to = if up {
            at.saturating_sub(count)
        } else {
            (at + count).min(lines.len() - 1)
        };
        if to == at {
            return;
        }
        let (ix, page, hit, block) = lines[to].clone();
        let len = self.app.update(cx, |app, _| {
            app.store
                .page_state(&page)
                .ok()
                .and_then(|st| st.block(&block).map(|b| b.text.len()))
        });
        let Some(len) = len else { return };
        let next = if hit == edit.hit {
            edit.with_block(block)
        } else {
            self.reference_edit(edit.panel.clone(), page, hit, block)
        };
        let (caret, goal) = if up {
            (len, Goal::LastLine(x))
        } else {
            (0, Goal::FirstLine(x))
        };
        self.edit_in_reference(next, Some(caret), Some(goal), window, cx);
        self.list.scroll_to_reveal_item(ix);
    }

    fn run_in_reference(
        &mut self,
        edit: RefEdit,
        window: &mut Window,
        cx: &mut Context<Self>,
        plan: impl FnOnce(&PageState) -> Result<Plan, DomainError>,
    ) {
        let planned = self
            .app
            .update(cx, |app, _| app.store.page_state(&edit.page).ok().map(plan));
        let Some(Ok(plan)) = planned else { return };
        self.changed_beyond_ref_edit = true;
        let caret = self.editor.read(cx).cursor();
        let focus = self.apply_plan(&edit.page, plan, cx);
        let (block, caret) = focus.map_or((edit.block.clone(), caret), |f| (f.block, f.offset));
        let next = edit.with_block(block);
        self.pin_reference_children(&next, cx);
        self.edit_in_reference(next, Some(caret), None, window, cx);
    }

    fn pin_reference_children(&mut self, edit: &RefEdit, cx: &mut Context<Self>) {
        let read = self.app.update(cx, |app, _| {
            let st = app.store.page_state(&edit.page).ok()?;
            let text = st.block(&edit.hit)?.text.clone();
            let shown: Vec<RefChild> = st
                .live_children(Some(&edit.hit))
                .iter()
                .filter_map(|c| st.block(c))
                .map(|b| RefChild {
                    block: b.id.clone(),
                    text: b.text.clone(),
                    kind: b.kind,
                    checked: b.checked,
                })
                .collect();
            Some((
                text,
                RefChildren {
                    total: shown.len(),
                    shown,
                },
            ))
        });
        let Some((text, children)) = read else { return };
        self.expanded_children.insert(edit.hit.clone());
        self.ref_children_cache
            .insert((edit.hit.clone(), true), children);
        self.show_reference_text(&edit.hit, &text);
        self.cycle.invalidate(Invalidation::rows());
    }

    fn show_reference_text(&mut self, block: &BlockId, text: &str) {
        let journal = self.mode.journal_mut().into_iter();
        let cached = journal.flat_map(|j| j.refs.values_mut());
        std::iter::once(&mut self.refs)
            .chain(cached)
            .flat_map(|r| r.groups.iter_mut())
            .flat_map(|g| g.hits.iter_mut())
            .chain(
                self.ref_edit
                    .iter_mut()
                    .filter_map(|r| r.kept.as_mut())
                    .map(|k| &mut k.hit),
            )
            .filter(|h| &h.block == block)
            .for_each(|h| h.text = text.to_string());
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
