use gpui::{px, Context, ListOffset, Window};
use utopia_core::outline;
use utopia_core::undo::Caret;
use utopia_core::{BlockId, BlockKind, PageId};

use super::model::{start_note, DraggedBlock, Invalidation, Item, Mode};
use super::{PageView, PageViewEvent, RowItem};
use crate::editor::EditTarget;
use crate::field::Goal;
use crate::rich::LinkTarget;

impl PageView {
    pub(super) fn focus_edge(
        &mut self,
        page: &PageId,
        first: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let block = if first {
            self.items.iter().find_map(|i| match i {
                Item::Row(r) if r.embed == 0 && r.page == *page => Some(r.block.clone()),
                _ => None,
            })
        } else {
            self.items.iter().rev().find_map(|i| match i {
                Item::Row(r) if r.embed == 0 && r.page == *page => Some(r.block.clone()),
                _ => None,
            })
        };
        let Some(block) = block else {
            return;
        };
        let caret = first.then_some(0);
        self.edit(page.clone(), block, caret, None, window, cx);
    }

    pub fn focus_first(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.page() else {
            return;
        };
        let first = self.items.iter().find_map(|i| match i {
            Item::Row(r) if r.embed == 0 && r.page == page => Some(r.block.clone()),
            _ => None,
        });
        let block = match first {
            Some(b) => b,
            None => {
                let zoom = self.zoom();
                let created = self.app.update(cx, |app, cx| {
                    let r = match &zoom {
                        Some(z) => {
                            let plan = app
                                .store
                                .page_state(&page)
                                .map(|st| outline::append_block(st, Some(z)));
                            plan.and_then(|p| app.store.execute_plan(&page, p, None))
                                .map(|f| f.map(|f| (f.block, true)))
                        }
                        None => start_note(&mut app.store, &page).map(|n| Some((n.block, n.wrote))),
                    };
                    let structural = match &r {
                        Ok(Some((_, wrote))) => *wrote,
                        _ => true,
                    };
                    let b = app.report(r).flatten();
                    app.changed(vec![page.clone()], structural, cx);
                    b
                });
                self.rebuild(cx);
                match created {
                    Some((block, _)) => block,
                    None => return,
                }
            }
        };
        self.edit(page, block, Some(0), None, window, cx);
    }

    pub fn reveal_block(&mut self, block: &BlockId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.page() else {
            return;
        };
        let zoom = self.zoom();
        let mut unfolded = false;
        let reachable = self.app.update(cx, |app, _| {
            let Ok(st) = app.store.page_state(&page) else {
                return true;
            };
            let inside = match &zoom {
                None => true,
                Some(z) => z != block && st.ancestors(block).contains(z),
            };
            for a in st.ancestors(block) {
                if app.store.is_collapsed(&a) {
                    let _ = app.store.set_collapsed(&a, false);
                    unfolded = true;
                }
            }
            inside
        });
        if !reachable {
            self.set_mode(Mode::Page { page }, cx);
        } else if unfolded {
            self.cycle.invalidate(Invalidation::rows());
        }
        self.focus_block(block, None, window, cx);
    }

    pub fn focus_block(
        &mut self,
        block: &BlockId,
        offset: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.rebuild_if_dirty(cx);
        let page = self
            .items
            .iter()
            .find_map(|i| match i {
                Item::Row(r) if r.block == *block => Some(r.page.clone()),
                _ => None,
            })
            .or_else(|| {
                let pages: Vec<PageId> = match self.journal() {
                    Some(j) => j.pages.clone(),
                    None => self.page().into_iter().collect(),
                };
                pages.into_iter().find(|p| {
                    self.app.update(cx, |app, _| {
                        app.store
                            .page_state(p)
                            .ok()
                            .is_some_and(|st| st.is_live(block))
                    })
                })
            });
        if let Some(page) = page {
            self.edit(page, block.clone(), offset, None, window, cx);
        }
    }

    pub(super) fn edit(
        &mut self,
        page: PageId,
        block: BlockId,
        caret: Option<usize>,
        goal: Option<Goal>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(edit) = self.reference_edit_for(&page, &block, cx) {
            self.continue_in_reference(edit, caret, goal, window, cx);
            return;
        }
        self.drop_reference_edit();
        self.clear_block_selection(cx);
        let composing = self.editor.read(cx).composing();
        let previous = self.property_edit.take();
        self.property_edit = self.is_property_block(&block).then(|| block.clone());
        let line = crate::appearance::density(cx).line_height();
        let under_heading = self
            .row_index(&block)
            .is_some_and(|ix| self.row_overlaps_pinned_day(ix, line));
        self.rebuild_if_dirty(cx);
        let drawn = self.row_index(&block).is_some();
        if !drawn {
            let zoom_root = self.zoom().as_ref() == Some(&block);
            let live_here = self.app.update(cx, |app, _| {
                app.store
                    .page_state(&page)
                    .ok()
                    .is_some_and(|st| st.is_live(&block))
            });
            if zoom_root || !live_here {
                self.editor.update(cx, |e, cx| e.end(cx));
                return;
            }
        }
        let host = cx.entity_id();
        self.editor.update(cx, |e, cx| {
            e.begin(
                EditTarget {
                    host,
                    page,
                    block: block.clone(),
                    property: self.property_edit.as_ref() == Some(&block),
                },
                caret,
                goal,
                window,
                cx,
            )
        });
        if let Some(old) = previous {
            if !composing && self.property_edit.as_ref() != Some(&old) {
                self.finish_property_block(old, cx);
            }
        }
        if !drawn {
            self.rebuild(cx);
        }
        let in_bar = self.property_edit.as_ref() == Some(&block);
        let ix = if in_bar { None } else { self.row_index(&block) };
        self.splice_items(self.items.len(), cx);
        if in_bar {
            cx.notify();
            return;
        }
        match ix {
            Some(ix) if under_heading => self.list.scroll_to(ListOffset {
                item_ix: ix,
                offset_in_item: -px(self.sticky_height()),
            }),
            Some(ix) => {
                self.list.scroll_to_reveal_item(ix);
                self.leave_room_for_the_pinned_day(ix);
            }
            None => self.editor.update(cx, |e, cx| e.end(cx)),
        }
        cx.notify();
    }

    pub(super) fn row_overlaps_pinned_day(&self, ix: usize, line_height: f32) -> bool {
        if self.sticky_heading().is_none() {
            return false;
        }
        let viewport = self.list.viewport_bounds();
        if viewport.size.height > px(0.) {
            if let Some(row) = self.list.bounds_for_item(ix) {
                return row.top() < viewport.top() + px(self.sticky_height());
            }
        }
        if -self.list.logical_scroll_top().offset_in_item >= px(self.sticky_height()) {
            return false;
        }
        let rows = (self.sticky_height() / line_height.max(1.)).ceil() as usize;
        ix <= self.list.logical_scroll_top().item_ix + rows
    }

    pub(super) fn leave_room_for_the_pinned_day(&self, ix: usize) {
        let top = self.list.logical_scroll_top();
        if top.item_ix != ix || top.offset_in_item > px(0.) {
            return;
        }
        if self.sticky_heading().is_some() {
            self.list.scroll_to(ListOffset {
                item_ix: ix,
                offset_in_item: -px(self.sticky_height()),
            });
        }
    }

    pub(super) fn row_index(&self, block: &BlockId) -> Option<usize> {
        self.items
            .iter()
            .position(|i| matches!(i, Item::Row(r) if r.block == *block))
    }

    pub(super) fn restore(&mut self, caret: &Caret, window: &mut Window, cx: &mut Context<Self>) {
        let mine = match self.editor.read(cx).target() {
            Some(t) => t.host == cx.entity_id(),
            None => !self.compact,
        };
        if mine {
            self.restore_caret(caret, window, cx);
        }
    }

    pub fn restore_caret(
        &mut self,
        caret: &Caret,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let in_reference = self.reference_edit_for(&caret.page, &caret.block, cx);
        self.rebuild(cx);
        if let Some(edit) = in_reference {
            self.continue_in_reference(edit, Some(caret.offset), None, window, cx);
        } else {
            self.edit(
                caret.page.clone(),
                caret.block.clone(),
                Some(caret.offset),
                None,
                window,
                cx,
            );
        }
        self.editor
            .read(cx)
            .target()
            .is_some_and(|t| t.block == caret.block)
    }

    pub(super) fn toggle_collapse(&mut self, block: &BlockId, cx: &mut Context<Self>) {
        self.app.update(cx, |app, cx| {
            let c = app.store.is_collapsed(block);
            let r = app.store.set_collapsed(block, !c);
            app.report(r);
            app.changed(Vec::new(), false, cx);
        });
        self.cycle.invalidate(Invalidation::rows());
        cx.notify();
    }

    pub(super) fn toggle_collapse_all(&mut self, page: &PageId, cx: &mut Context<Self>) {
        self.app.update(cx, |app, cx| {
            let Ok(st) = app.store.page_state(page).cloned() else {
                return;
            };
            let parents: Vec<BlockId> = st
                .live_preorder()
                .into_iter()
                .map(|(id, _)| id)
                .filter(|id| st.has_live_children(id))
                .collect();
            let any_collapsed = parents.iter().any(|p| app.store.is_collapsed(p));
            for p in parents {
                let r = app.store.set_collapsed(&p, !any_collapsed);
                app.report(r);
            }
            app.changed(Vec::new(), false, cx);
        });
        self.cycle.invalidate(Invalidation::rows());
        cx.notify();
    }

    pub(super) fn zoom_out(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.page() else {
            return;
        };
        let Some(z) = self.zoom() else { return };
        let parent = self.app.update(cx, |app, _| {
            app.store
                .page_state(&page)
                .ok()
                .and_then(|st| st.parent_of(&z))
        });
        self.editor.update(cx, |e, cx| e.end(cx));
        self.open(page, parent, cx);
        self.focus_block(&z, None, window, cx);
    }

    pub(super) fn follow(
        &mut self,
        link: LinkTarget,
        row: Option<&RowItem>,
        sidebar: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match link {
            LinkTarget::Page(title) => {
                let page = self.app.update(cx, |app, cx| {
                    let found = app.store.find_page(&title).ok().flatten();
                    match found {
                        Some(p) => Some(p),
                        None => {
                            let r = app.store.create_page(&title);
                            let p = app.report(r);
                            app.changed(Vec::new(), true, cx);
                            p
                        }
                    }
                });
                if let Some(page) = page {
                    self.editor.update(cx, |e, cx| e.end(cx));
                    self.emit_open(page, None, None, sidebar, window, cx);
                }
            }
            LinkTarget::Block(uid) => {
                if sidebar || row.is_none() {
                    if let Ok(Some(b)) = self.app.read(cx).store.block_row(&BlockId(uid.clone())) {
                        self.editor.update(cx, |e, cx| e.end(cx));
                        self.emit_open(b.page_id, Some(b.id), None, sidebar, window, cx);
                    }
                } else if let Some(row) = row {
                    let key = (row.block.clone(), uid);
                    if !self.open_embeds.remove(&key) {
                        self.open_embeds.insert(key);
                    }
                    self.rebuild(cx);
                    cx.notify();
                }
            }
            LinkTarget::Url(url) if url.starts_with("pdfpage:") => {
                let rest = &url["pdfpage:".len()..];
                let (hash, page) = rest.split_once('#').unwrap_or((rest, "1"));
                let page = page.parse::<usize>().unwrap_or(1).saturating_sub(1);
                let name = self
                    .app
                    .read(cx)
                    .store
                    .attachment(hash)
                    .ok()
                    .flatten()
                    .map_or_else(|| "PDF".to_string(), |a| a.name);
                let host = row.and_then(|r| {
                    self.app
                        .read(cx)
                        .store
                        .block_row(&r.block)
                        .ok()
                        .flatten()
                        .and_then(|b| b.parent_id)
                });
                cx.emit(PageViewEvent::OpenPdf {
                    hash: hash.to_string(),
                    name,
                    page: Some(page),
                    host,
                });
            }
            LinkTarget::Url(url) => match url.strip_prefix("blob:") {
                Some(hash) => {
                    let store = &self.app.read(cx).store;
                    let pdf = store
                        .attachment(hash)
                        .ok()
                        .flatten()
                        .filter(|a| a.mime == "application/pdf");
                    match (pdf, store.blob_path(hash)) {
                        (Some(a), Some(_)) => cx.emit(PageViewEvent::OpenPdf {
                            hash: a.hash,
                            name: a.name,
                            page: None,
                            host: row.map(|r| r.block.clone()),
                        }),
                        (None, Some(p)) => cx.open_with_system(&p),
                        _ => {}
                    }
                }
                None => cx.open_url(&url),
            },
        }
        let _ = window;
    }

    pub(super) fn drop_block(
        &mut self,
        d: &DraggedBlock,
        target: &RowItem,
        cx: &mut Context<Self>,
    ) {
        if d.block == target.block {
            return;
        }
        if d.page != target.page {
            let (dp, tp) = (d.page.clone(), target.page.clone());
            self.app.update(cx, |app, cx| {
                let parent = app
                    .store
                    .page_state(&tp)
                    .ok()
                    .and_then(|st| st.parent_of(&target.block));
                let r = app.store.move_block_to_page(
                    &dp,
                    &d.block,
                    &tp,
                    parent.as_ref(),
                    Some(&target.block),
                );
                app.report(r);
                app.changed(vec![dp.clone(), tp.clone()], true, cx);
            });
            cx.notify();
            return;
        }
        let page = d.page.clone();
        let plan = self.app.update(cx, |app, _| {
            app.store.page_state(&page).ok().map(|st| {
                outline::move_to(
                    st,
                    &d.block,
                    st.parent_of(&target.block).as_ref(),
                    Some(&target.block),
                )
            })
        });
        if let Some(Ok(plan)) = plan {
            self.apply_plan(&page, plan, cx);
            cx.notify();
        }
    }

    pub(super) fn toggle_checked(&mut self, r: &RowItem, cx: &mut Context<Self>) {
        let (page, block, checked) = (r.page.clone(), r.block.clone(), !r.checked);
        self.app.update(cx, |app, cx| {
            let res = app
                .store
                .set_block_kind(&page, &block, BlockKind::Todo, checked);
            app.report(res);
            app.changed(vec![page.clone()], true, cx);
        });
        self.cycle.invalidate(Invalidation::rows());
        cx.notify();
    }
}
