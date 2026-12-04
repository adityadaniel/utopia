use std::collections::HashSet;

use gpui::{
    div, prelude::*, AnyElement, ClipboardItem, Context, MouseButton, MouseMoveEvent, Window,
};
use utopia_core::outline;
use utopia_core::{BlockId, PageId};

use super::{Item, PageView, RowItem};
use crate::actions::{
    Backspace, Copy, Cut, Delete, Escape, SelectAll, SelectDown, SelectUp, BLOCK_SELECTION_CONTEXT,
};
use crate::editor::EditTarget;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct BlockSelection {
    pub(super) page: PageId,
    pub(super) anchor: BlockId,
    pub(super) head: BlockId,
}

impl PageView {
    pub fn block_selection(&self) -> Option<(PageId, Vec<BlockId>)> {
        let sel = self.block_selection.as_ref()?;
        let mut rows: Vec<BlockId> = self.selected_rows.iter().cloned().collect();
        rows.sort_by_key(|b| self.row_index(b).unwrap_or(usize::MAX));
        Some((sel.page.clone(), rows))
    }

    pub(super) fn is_block_selected(&self, row: &RowItem) -> bool {
        row.embed == 0
            && self.selected_rows.contains(&row.block)
            && self
                .block_selection
                .as_ref()
                .is_some_and(|s| s.page == row.page)
    }

    fn selectable_rows(&self, page: &PageId, cx: &mut Context<Self>) -> Vec<BlockId> {
        let zoom = if self.page().as_ref() == Some(page) {
            self.zoom()
        } else {
            None
        };
        let collapsed = self.app.read(cx).store.collapsed_set().clone();
        let rows = self.app.update(cx, |app, _| {
            app.store.page_state(page).ok().map(|st| {
                st.visible_rows(zoom.as_ref(), &|b| collapsed.contains(b))
                    .into_iter()
                    .map(|(b, _)| b)
                    .collect::<Vec<_>>()
            })
        });
        let own = self.page().as_ref() == Some(page)
            || self.journal().is_some_and(|j| j.pages.contains(page));
        if !own {
            return Vec::new();
        }
        let drawn: HashSet<&BlockId> = self
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Row(r) if r.embed == 0 && r.page == *page => Some(&r.block),
                _ => None,
            })
            .collect();
        rows.unwrap_or_default()
            .into_iter()
            .filter(|b| drawn.contains(b) && !self.is_property_block(b))
            .collect()
    }

    fn selection_roots(&mut self, cx: &mut Context<Self>) -> Option<(PageId, Vec<BlockId>)> {
        let sel = self.block_selection.clone()?;
        let rows = self.selectable_rows(&sel.page, cx);
        let a = rows.iter().position(|b| *b == sel.anchor)?;
        let h = rows.iter().position(|b| *b == sel.head)?;
        let range = &rows[a.min(h)..=a.max(h)];
        let roots = self.app.update(cx, |app, _| {
            app.store
                .page_state(&sel.page)
                .ok()
                .map(|st| outline::selection_roots(st, range))
        })?;
        (!roots.is_empty()).then_some((sel.page, roots))
    }

    pub(super) fn refresh_block_selection(&mut self, cx: &mut Context<Self>) {
        if self.block_selection.is_none() {
            self.selected_rows.clear();
            return;
        }
        let Some((page, roots)) = self.selection_roots(cx) else {
            self.block_selection = None;
            self.selected_rows.clear();
            return;
        };
        self.selected_rows = self.app.update(cx, |app, _| {
            app.store
                .page_state(&page)
                .ok()
                .map(|st| roots.iter().flat_map(|r| st.subtree(r, true)).collect())
                .unwrap_or_default()
        });
    }

    pub(super) fn select_blocks(
        &mut self,
        page: PageId,
        anchor: BlockId,
        head: BlockId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editor.read(cx).target().is_some() {
            self.editor.update(cx, |e, cx| e.end(cx));
        }
        self.block_selection = Some(BlockSelection { page, anchor, head });
        self.refresh_block_selection(cx);
        if self.block_selection.is_some() {
            let handle = self.selection_focus.clone();
            cx.defer_in(window, move |_, window, _| window.focus(&handle));
        }
        cx.notify();
    }

    pub(super) fn clear_block_selection(&mut self, cx: &mut Context<Self>) {
        if self.block_selection.take().is_some() || !self.selected_rows.is_empty() {
            self.selected_rows.clear();
            cx.notify();
        }
    }

    pub(super) fn select_from_editor(
        &mut self,
        t: &EditTarget,
        up: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows = self.selectable_rows(&t.page, cx);
        let Some(ix) = rows.iter().position(|b| *b == t.block) else {
            return;
        };
        let next = if up {
            ix.checked_sub(1)
        } else {
            (ix + 1 < rows.len()).then_some(ix + 1)
        };
        let head = next.map_or_else(|| t.block.clone(), |i| rows[i].clone());
        self.select_blocks(t.page.clone(), t.block.clone(), head, window, cx);
    }

    pub(super) fn select_all_blocks(
        &mut self,
        page: &PageId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows = self.selectable_rows(page, cx);
        if let (Some(first), Some(last)) = (rows.first(), rows.last()) {
            self.select_blocks(page.clone(), first.clone(), last.clone(), window, cx);
        }
    }

    pub(super) fn shift_click_row(
        &mut self,
        row: &RowItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if row.embed > 0 {
            return false;
        }
        let anchor = match &self.block_selection {
            Some(sel) if sel.page == row.page => sel.anchor.clone(),
            _ => {
                let host = cx.entity_id();
                match self.editor.read(cx).target() {
                    Some(t) if t.host == host && t.page == row.page && t.block != row.block => {
                        t.block.clone()
                    }
                    _ => return false,
                }
            }
        };
        let rows = self.selectable_rows(&row.page, cx);
        if !rows.contains(&anchor) || !rows.contains(&row.block) {
            return false;
        }
        self.select_blocks(row.page.clone(), anchor, row.block.clone(), window, cx);
        true
    }

    pub(super) fn press_row(&mut self, row: &RowItem) {
        self.press = (row.embed == 0).then(|| row.block.clone());
    }

    pub(super) fn drag_over_row(
        &mut self,
        row: &RowItem,
        e: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if e.pressed_button != Some(MouseButton::Left) {
            self.press = None;
            return;
        }
        if cx.has_active_drag() || row.embed > 0 {
            return;
        }
        let Some(press) = self.press.clone() else {
            return;
        };
        if let Some(sel) = &self.block_selection {
            if sel.page != row.page || sel.head == row.block {
                return;
            }
            let anchor = sel.anchor.clone();
            if self.selectable_rows(&row.page, cx).contains(&row.block) {
                self.select_blocks(row.page.clone(), anchor, row.block.clone(), window, cx);
            }
            return;
        }
        if press == row.block {
            return;
        }
        let rows = self.selectable_rows(&row.page, cx);
        if rows.contains(&press) && rows.contains(&row.block) {
            self.select_blocks(row.page.clone(), press, row.block.clone(), window, cx);
        }
    }

    fn move_head(&mut self, up: bool, cx: &mut Context<Self>) {
        let Some(sel) = self.block_selection.clone() else {
            return;
        };
        let rows = self.selectable_rows(&sel.page, cx);
        let (Some(a), Some(h)) = (
            rows.iter().position(|b| *b == sel.anchor),
            rows.iter().position(|b| *b == sel.head),
        ) else {
            return;
        };
        let next = if up {
            h.checked_sub(1)
        } else if h >= a {
            (h + 1..rows.len()).find(|&i| !self.selected_rows.contains(&rows[i]))
        } else {
            Some(h + 1)
        };
        let Some(next) = next else {
            return;
        };
        let mut head = rows[next].clone();
        if next > a {
            let ancestors = self.app.update(cx, |app, _| {
                app.store
                    .page_state(&sel.page)
                    .ok()
                    .map(|st| st.ancestors(&head))
                    .unwrap_or_default()
            });
            if let Some(top) = rows[a..next].iter().find(|r| ancestors.contains(r)) {
                head = top.clone();
            }
        }
        self.block_selection = Some(BlockSelection { head, ..sel });
        self.refresh_block_selection(cx);
        cx.notify();
    }

    fn selection_markdown(&mut self, cx: &mut Context<Self>) -> Option<String> {
        let (page, roots) = self.selection_roots(cx)?;
        self.app.update(cx, |app, _| {
            app.store
                .page_state(&page)
                .ok()
                .map(|st| utopia_core::markdown::blocks_to_markdown(st, &roots))
        })
    }

    fn copy_selection(&mut self, cx: &mut Context<Self>) {
        if let Some(md) = self.selection_markdown(cx) {
            cx.write_to_clipboard(ClipboardItem::new_string(md));
        }
    }

    fn delete_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((page, roots)) = self.selection_roots(cx) else {
            return;
        };
        let zoom = if self.page().as_ref() == Some(&page) {
            self.zoom()
        } else {
            None
        };
        let collapsed = self.app.read(cx).store.collapsed_set().clone();
        let now = self.app.read(cx).store.now();
        self.clear_block_selection(cx);
        self.run_plan(
            &page,
            |st| outline::delete_roots(st, &roots, now, zoom.as_ref(), &|b| collapsed.contains(b)),
            window,
            cx,
        );
    }

    pub(super) fn render_selection_keys(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .absolute()
            .size_0()
            .track_focus(&self.selection_focus)
            .when(self.block_selection.is_some(), |d| {
                d.key_context(BLOCK_SELECTION_CONTEXT)
            })
            .on_action(cx.listener(|this, _: &Copy, _, cx| this.copy_selection(cx)))
            .on_action(cx.listener(|this, _: &Cut, window, cx| {
                this.copy_selection(cx);
                this.delete_selection(window, cx);
            }))
            .on_action(
                cx.listener(|this, _: &Backspace, window, cx| this.delete_selection(window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &Delete, window, cx| this.delete_selection(window, cx)),
            )
            .on_action(cx.listener(|this, _: &Escape, _, cx| this.clear_block_selection(cx)))
            .on_action(cx.listener(|this, _: &SelectUp, _, cx| this.move_head(true, cx)))
            .on_action(cx.listener(|this, _: &SelectDown, _, cx| this.move_head(false, cx)))
            .on_action(cx.listener(|this, _: &SelectAll, window, cx| {
                if let Some(page) = this.block_selection.as_ref().map(|s| s.page.clone()) {
                    this.select_all_blocks(&page, window, cx);
                }
            }))
            .into_any_element()
    }
}
