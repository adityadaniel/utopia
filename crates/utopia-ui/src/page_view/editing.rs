use gpui::{px, Context, Entity, Window};
use utopia_core::outline::{self, Focus, Plan};
use utopia_core::undo::Caret;
use utopia_core::{BlockId, PageId};
use utopia_store::RefHit;

use super::model::{CutPaste, Invalidation, Item};
use super::{PageView, PageViewEvent, RowItem};
use crate::editor::{BlockEditor, EditTarget, EditorEvent};
use crate::field::Goal;
use crate::pane_stack::Click;

impl PageView {
    pub(super) fn compute_suggestions(
        &self,
        page: &PageId,
        cx: &mut Context<Self>,
    ) -> Vec<(PageId, String, usize)> {
        let hits: Vec<RefHit> = self
            .refs
            .groups
            .iter()
            .flat_map(|g| g.hits.iter().cloned())
            .collect();
        self.app
            .read(cx)
            .store
            .co_references(&hits, page, &self.query.also)
            .unwrap_or_default()
            .into_iter()
            .map(|c| (c.page, c.title, c.hits))
            .collect()
    }

    pub(super) fn on_editor_event(
        &mut self,
        editor: &Entity<BlockEditor>,
        event: &EditorEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = editor.read(cx).target().cloned();
        if let EditorEvent::Restore(caret) = event {
            self.restore(caret, window, cx);
            return;
        }
        if let EditorEvent::Switched { from } = event {
            self.finish_property_block(from.clone(), cx);
            if self.property_edit.as_ref() == Some(from) {
                self.property_edit = None;
            }
            self.cycle.invalidate(Invalidation::rows());
            cx.notify();
            return;
        }
        if matches!(event, EditorEvent::Blurred) {
            self.finish_property_edit(cx);
            self.drop_stale_reference_edit(cx);
            self.catch_up_after_reference_edit(cx);
            let host = cx.entity_id();
            let editing_here = editor.read(cx).target().is_some_and(|t| t.host == host);
            if self.focused_rows > 0 || editing_here {
                self.splice_items(self.items.len(), cx);
                cx.notify();
            }
            return;
        }
        let Some(t) = target else { return };
        if t.host != cx.entity_id() {
            return;
        }
        if let Some(edit) = self.ref_edit.clone().filter(|r| r.block == t.block) {
            if !super::ref_edit::allowed_in_reference(event) {
                self.rebuild_if_dirty(cx);
                self.on_reference_key(edit, event, window, cx);
                return;
            }
        }
        self.rebuild_if_dirty(cx);
        match event {
            EditorEvent::Split { caret } => {
                if self.is_property_block(&t.block) {
                    let at_end = *caret >= editor.read(cx).field_text().len();
                    let last = self.is_last_property(&t.block);
                    self.editor.update(cx, |e, cx| e.end(cx));
                    if at_end && last {
                        self.focus_body(window, cx);
                    }
                    return;
                }
                let collapsed = self.app.read(cx).store.is_collapsed(&t.block);
                self.run_plan(
                    &t.page,
                    |st| outline::split_block(st, &t.block, *caret, collapsed),
                    window,
                    cx,
                );
            }
            EditorEvent::InsertAbove => {
                if self.is_property_block(&t.block) {
                    return;
                }
                self.run_plan(
                    &t.page,
                    |st| outline::insert_above(st, &t.block),
                    window,
                    cx,
                );
            }
            EditorEvent::Indent => {
                if self.is_property_block(&t.block) || self.indent_reaches_a_property(&t, cx) {
                    return;
                }
                let caret = editor.read(cx).cursor();
                self.run_plan_keep(&t, caret, |st| outline::indent(st, &t.block), window, cx);
            }
            EditorEvent::Outdent => {
                if self.is_property_block(&t.block) {
                    return;
                }
                let caret = editor.read(cx).cursor();
                let zoom = self.zoom();
                let at_zoom_root = self.app.update(cx, |app, _| {
                    app.store
                        .page_state(&t.page)
                        .ok()
                        .and_then(|st| st.parent_of(&t.block))
                        == zoom
                }) && zoom.is_some();
                if !at_zoom_root {
                    self.run_plan_keep(&t, caret, |st| outline::outdent(st, &t.block), window, cx);
                }
            }
            EditorEvent::MergeBackward => {
                let zoom = if self.page().as_ref() == Some(&t.page) {
                    self.zoom()
                } else {
                    None
                };
                let collapsed = self.app.read(cx).store.collapsed_set().clone();
                let properties: Vec<BlockId> = self
                    .header
                    .properties
                    .iter()
                    .map(|p| p.block.clone())
                    .collect();
                let blocked = self.app.update(cx, |app, _| {
                    let Ok(st) = app.store.page_state(&t.page) else {
                        return true;
                    };
                    let rows = st.visible_rows(zoom.as_ref(), &|b| collapsed.contains(b));
                    match rows.iter().position(|(r, _)| r == &t.block) {
                        Some(0) | None => true,
                        Some(ix) => properties.contains(&rows[ix - 1].0),
                    }
                });
                if blocked {
                    return;
                }
                let now = self.app.read(cx).store.now();
                self.run_plan(
                    &t.page,
                    |st| {
                        outline::merge_into_previous(
                            st,
                            &t.block,
                            zoom.as_ref(),
                            &|b| collapsed.contains(b),
                            now,
                        )
                    },
                    window,
                    cx,
                );
            }
            EditorEvent::Navigate { up, x, count } => {
                let count = (*count).max(1);
                if self.is_property_block(&t.block) {
                    let props = self.property_blocks();
                    let pos = props.iter().position(|b| b == &t.block);
                    let next = pos.and_then(|p| {
                        if *up {
                            Some((props[p.saturating_sub(count)].clone(), true))
                        } else {
                            props
                                .get(p.saturating_add(count))
                                .map(|b| (b.clone(), false))
                        }
                    });
                    match next {
                        Some((block, to_end)) => {
                            let x = x.unwrap_or(px(0.));
                            let goal = if *up {
                                Goal::LastLine(x)
                            } else {
                                Goal::FirstLine(x)
                            };
                            let len = self.block_text_len(&block, cx);
                            self.edit_property_at(
                                block,
                                to_end.then_some(len),
                                Some(goal),
                                window,
                                cx,
                            );
                        }
                        None if !*up => self.focus_body(window, cx),
                        None => {}
                    }
                    return;
                }
                let Some(ix) = self.row_index(&t.block) else {
                    return;
                };
                let rows: Vec<(usize, &RowItem)> = self
                    .items
                    .iter()
                    .enumerate()
                    .filter_map(|(i, it)| match it {
                        Item::Row(r) => Some((i, r)),
                        _ => None,
                    })
                    .collect();
                let Some(p) = rows.iter().position(|(i, _)| *i == ix) else {
                    return;
                };
                if *up && p < count {
                    let remaining = count - p;
                    let props = self.property_blocks();
                    if let Some(last) = props.get(props.len().saturating_sub(remaining)).cloned() {
                        let x = x.unwrap_or(px(0.));
                        let len = self.block_text_len(&last, cx);
                        self.edit_property_at(last, Some(len), Some(Goal::LastLine(x)), window, cx);
                        return;
                    }
                }
                let target = if *up {
                    p.saturating_sub(count)
                } else {
                    p.saturating_add(count).min(rows.len().saturating_sub(1))
                };
                if target == p {
                    return;
                }
                if let Some(r) = rows.get(target).map(|(_, r)| (*r).clone()) {
                    let x = x.unwrap_or(px(0.));
                    let goal = if *up {
                        Goal::LastLine(x)
                    } else {
                        Goal::FirstLine(x)
                    };
                    let caret = if *up { r.text.len() } else { 0 };
                    self.edit(r.page, r.block, Some(caret), Some(goal), window, cx);
                }
            }
            EditorEvent::GoEdge { first } => {
                self.focus_edge(&t.page, *first, window, cx);
            }
            EditorEvent::BlockEdge { to_start } => {
                let Some(ix) = self.row_index(&t.block) else {
                    return;
                };
                let rows: Vec<(usize, &RowItem)> = self
                    .items
                    .iter()
                    .enumerate()
                    .filter_map(|(i, it)| match it {
                        Item::Row(r) => Some((i, r)),
                        _ => None,
                    })
                    .collect();
                let pos = rows.iter().position(|(i, _)| *i == ix);
                let next = pos.and_then(|p| {
                    if *to_start {
                        p.checked_sub(1)
                    } else {
                        Some(p + 1)
                    }
                });
                if let Some(r) = next.and_then(|n| rows.get(n)).map(|(_, r)| (*r).clone()) {
                    let caret = to_start.then_some(0);
                    self.edit(r.page, r.block, caret, None, window, cx);
                }
            }
            EditorEvent::MoveBlock { up } => {
                if self.is_property_block(&t.block) {
                    return;
                }
                let caret = editor.read(cx).cursor();
                let up = *up;
                self.run_plan_keep(
                    &t,
                    caret,
                    |st| {
                        if up {
                            outline::move_up(st, &t.block)
                        } else {
                            outline::move_down(st, &t.block)
                        }
                    },
                    window,
                    cx,
                );
            }
            EditorEvent::ToggleCollapse => self.toggle_collapse(&t.block, cx),
            EditorEvent::ToggleCollapseAll => self.toggle_collapse_all(&t.page, cx),
            EditorEvent::ZoomIn => {
                self.editor.update(cx, |e, cx| e.end(cx));
                if self.page().as_ref() == Some(&t.page) && !self.is_journal() {
                    self.open(t.page.clone(), Some(t.block.clone()), cx);
                    self.focus_first(window, cx);
                } else {
                    cx.emit(PageViewEvent::Open {
                        page: t.page.clone(),
                        zoom: Some(t.block.clone()),
                        focus: Some(t.block.clone()),
                        sidebar: false,
                        click: Click::Plain,
                        replace: false,
                    });
                }
            }
            EditorEvent::ZoomOut => self.zoom_out(window, cx),
            EditorEvent::DeleteBlock => {
                let now = self.app.read(cx).store.now();
                self.run_plan(
                    &t.page,
                    |st| outline::delete_subtree(st, &t.block, now),
                    window,
                    cx,
                );
            }
            EditorEvent::DeleteBlocks { count, register } => {
                if self.is_property_block(&t.block) {
                    return;
                }
                self.yank_blocks(&t, *count, *register, true, cx);
                let now = self.app.read(cx).store.now();
                let zoom = if self.page().as_ref() == Some(&t.page) {
                    self.zoom()
                } else {
                    None
                };
                let collapsed = self.app.read(cx).store.collapsed_set().clone();
                self.run_plan(
                    &t.page,
                    |st| {
                        outline::delete_blocks(st, &t.block, *count, now, zoom.as_ref(), &|b| {
                            collapsed.contains(b)
                        })
                    },
                    window,
                    cx,
                );
            }
            EditorEvent::YankBlocks { count, register } => {
                self.yank_blocks(&t, *count, *register, false, cx)
            }
            EditorEvent::PasteBlocks { before, count } => {
                if self.is_property_block(&t.block) {
                    return;
                }
                self.paste_blocks(&t, *before, *count, window, cx)
            }
            EditorEvent::JoinNext { count } => {
                if self.is_property_block(&t.block) {
                    return;
                }
                let zoom = if self.page().as_ref() == Some(&t.page) {
                    self.zoom()
                } else {
                    None
                };
                let collapsed = self.app.read(cx).store.collapsed_set().clone();
                let now = self.app.read(cx).store.now();
                self.run_plan(
                    &t.page,
                    |st| {
                        outline::join_next(
                            st,
                            &t.block,
                            *count,
                            zoom.as_ref(),
                            &|b| collapsed.contains(b),
                            now,
                        )
                    },
                    window,
                    cx,
                );
            }
            EditorEvent::PasteOutline(text) => {
                let sel = editor.read(cx).selection();
                self.run_plan(
                    &t.page,
                    |st| outline::paste(st, &t.block, sel.clone(), text),
                    window,
                    cx,
                );
            }
            EditorEvent::ExtractRequested => {
                self.editor.update(cx, |e, cx| e.end(cx));
                cx.emit(PageViewEvent::RequestExtract {
                    page: t.page.clone(),
                    block: t.block.clone(),
                });
            }
            EditorEvent::InsertTemplate(template) => {
                let first = self.app.update(cx, |app, cx| {
                    let parent = app
                        .store
                        .page_state(&t.page)
                        .ok()
                        .and_then(|st| st.parent_of(&t.block));
                    let r = app.store.apply_template(
                        &t.page,
                        parent.as_ref(),
                        Some(&t.block),
                        template,
                    );
                    let f = app.report(r).flatten();
                    app.changed(vec![t.page.clone()], true, cx);
                    f
                });
                self.rebuild(cx);
                if let Some(f) = first {
                    self.edit(t.page.clone(), f, None, None, window, cx);
                }
            }
            EditorEvent::SelectBlocks { up } => self.select_from_editor(&t, *up, window, cx),
            EditorEvent::SelectAllBlocks => self.select_all_blocks(&t.page, window, cx),
            EditorEvent::Restore(_)
            | EditorEvent::Blurred
            | EditorEvent::Switched { .. }
            | EditorEvent::VimChanged => {}
        }
    }

    pub(super) fn apply_plan(
        &mut self,
        page: &PageId,
        plan: Plan,
        cx: &mut Context<Self>,
    ) -> Option<Focus> {
        let caret_before = {
            let e = self.editor.read(cx);
            e.target().map(|t| Caret {
                page: t.page.clone(),
                block: t.block.clone(),
                offset: e.cursor(),
            })
        };
        let page = page.clone();
        let focus = self.app.update(cx, |app, cx| {
            let r = app.store.execute_plan(&page, plan, caret_before);
            let f = app.report(r).flatten();
            app.changed(vec![page.clone()], true, cx);
            f
        });
        self.rebuild(cx);
        focus
    }

    pub(super) fn run_plan(
        &mut self,
        page: &PageId,
        plan: impl FnOnce(&utopia_core::PageState) -> Result<Plan, utopia_core::DomainError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let plan = self
            .app
            .update(cx, |app, _| app.store.page_state(page).ok().map(plan));
        let Some(Ok(plan)) = plan else { return };
        if let Some(f) = self.apply_plan(page, plan, cx) {
            self.edit(page.clone(), f.block, Some(f.offset), None, window, cx);
        }
    }

    pub(super) fn run_plan_keep(
        &mut self,
        t: &EditTarget,
        caret: usize,
        plan: impl FnOnce(&utopia_core::PageState) -> Result<Plan, utopia_core::DomainError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let p = self
            .app
            .update(cx, |app, _| app.store.page_state(&t.page).ok().map(plan));
        let Some(Ok(plan)) = p else { return };
        self.apply_plan(&t.page, plan, cx);
        self.edit(
            t.page.clone(),
            t.block.clone(),
            Some(caret),
            None,
            window,
            cx,
        );
    }

    pub(super) fn yank_blocks(
        &mut self,
        t: &EditTarget,
        count: usize,
        register: Option<char>,
        is_cut: bool,
        cx: &mut Context<Self>,
    ) {
        if register == Some('_') {
            return;
        }
        let data = self.app.update(cx, |app, _| {
            let st = app.store.page_state(&t.page).ok()?;
            let rows = outline::block_tree(st, &t.block, count).ok()?;
            let roots = outline::block_roots(st, &t.block, count).ok()?;
            let markdown = utopia_core::markdown::blocks_to_markdown(st, &roots);
            let ids = if is_cut {
                outline::block_ids(st, &t.block, count).ok()
            } else {
                None
            };
            Some((rows, markdown, ids))
        });
        let Some((tree, markdown, ids)) = data else {
            return;
        };
        if tree.is_empty() {
            return;
        }
        let cut = ids
            .filter(|i| !i.is_empty())
            .map(|ids| (t.page.clone(), ids));
        crate::vim::remember(crate::vim::Register::Blocks {
            markdown: markdown.clone(),
            tree,
            cut,
        });
        if !is_cut || register == Some('+') {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(markdown.clone()));
            crate::vim::clipboard_written(&markdown);
        } else {
            let current = cx.read_from_clipboard().and_then(|c| c.text());
            crate::vim::clipboard_at_register(current);
        }
    }

    pub(super) fn paste_blocks(
        &mut self,
        t: &EditTarget,
        before: bool,
        count: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let crate::vim::Register::Blocks { tree, cut, .. } = crate::vim::last() else {
            return;
        };
        if tree.is_empty() {
            return;
        }
        let mut spent = false;
        if let Some((src, ids)) = cut.clone() {
            let alive = self.app.update(cx, |app, _| {
                let Ok(st) = app.store.page_state(&src) else {
                    return false;
                };
                !ids.is_empty()
                    && ids.iter().all(|i| {
                        st.block(i)
                            .is_some_and(|b| b.deleted_at.is_some() && b.moved_to.is_none())
                    })
            });
            spent = !alive;
            if alive && src == t.page {
                let plan = self.app.update(cx, |app, _| {
                    let st = app.store.page_state(&src).ok()?;
                    Some(outline::restore_after(st, &ids, &t.block, before))
                });
                match plan {
                    Some(Ok(plan)) => {
                        if let Some(f) = self.apply_plan(&t.page, plan, cx) {
                            crate::vim::forget_cut();
                            self.edit(t.page.clone(), f.block, Some(f.offset), None, window, cx);
                        }
                        return;
                    }
                    Some(Err(utopia_core::DomainError::TooDeep)) => return,
                    _ => spent = true,
                }
            } else if alive {
                let place = self.app.update(cx, |app, _| {
                    let st = app.store.page_state(&t.page).ok()?;
                    let after = if before {
                        st.prev_sibling(&t.block, false)
                    } else {
                        Some(t.block.clone())
                    };
                    Some((st.parent_of(&t.block), after))
                });
                if let Some((parent, after)) = place {
                    let moved = self.app.update(cx, |app, cx| {
                        let r = app.store.restore_and_move_to_page(
                            &src,
                            &ids,
                            &t.page,
                            parent.as_ref(),
                            after.as_ref(),
                        );
                        match r {
                            Ok(()) => {
                                app.changed(vec![src.clone(), t.page.clone()], true, cx);
                                CutPaste::Moved
                            }
                            Err(utopia_store::StoreError::Domain(
                                utopia_core::DomainError::TooDeep,
                            )) => CutPaste::NoRoom,
                            Err(e) => {
                                app.report::<()>(Err(e));
                                CutPaste::Spent
                            }
                        }
                    });
                    match moved {
                        CutPaste::Moved => {
                            crate::vim::forget_cut();
                            self.rebuild(cx);
                            if let Some(first) = ids.first().cloned() {
                                self.edit(t.page.clone(), first, Some(0), None, window, cx);
                            }
                            return;
                        }
                        CutPaste::NoRoom => return,
                        CutPaste::Spent => spent = true,
                    }
                }
            }
        }
        if spent {
            crate::vim::forget_cut();
        }
        self.run_plan(
            &t.page,
            |st| outline::insert_tree_after(st, &t.block, &tree, before, count),
            window,
            cx,
        );
    }
}
