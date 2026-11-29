use gpui::{
    anchored, deferred, div, point, prelude::*, px, AnyElement, ClipboardItem, Context, EntityId,
    MouseButton, MouseDownEvent, Pixels, Point, Window,
};
use utopia_core::{BlockId, BlockKind, PageId};
use utopia_store::Store;

use crate::app_state::Changed;
use crate::editor::write_block_reference;
use crate::icons::{icon, Icon, ICON_SIZE};
use crate::theme::{menu_divider, page_menu_surface, quiet_control, Theme, MENU_OFFSET};

use super::{MainContent, ViewMode, Workspace};

#[derive(Clone, PartialEq)]
pub(super) struct BlockMenu {
    source: EntityId,
    page: PageId,
    block: BlockId,
    kind: BlockKind,
    position: Point<Pixels>,
    opened_version: u64,
}

impl Workspace {
    pub fn block_menu_open(&self) -> bool {
        self.block_menu.is_some()
    }

    pub(super) fn toggle_block_menu(
        &mut self,
        source: EntityId,
        page: &PageId,
        block: &BlockId,
        position: Point<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let same_block = self.block_menu.as_ref().is_some_and(|open| {
            open.source == source && &open.block == block && &open.page == page
        });
        if same_block {
            self.close_block_menu(cx);
            return;
        }
        if !self.block_menu_source_visible(source, window) {
            return;
        }
        self.finish_edit(cx);
        self.block_menu = self.app.update(cx, |app, _| {
            live_block_kind(&mut app.store, page, block).map(|kind| BlockMenu {
                source,
                page: page.clone(),
                block: block.clone(),
                kind,
                position,
                opened_version: app.version,
            })
        });
        cx.notify();
    }

    pub(super) fn close_block_menu(&mut self, cx: &mut Context<Self>) {
        if self.block_menu.take().is_some() {
            cx.notify();
        }
    }

    pub(super) fn close_block_menu_for_view(&mut self, source: EntityId, cx: &mut Context<Self>) {
        if self
            .block_menu
            .as_ref()
            .is_some_and(|menu| menu.source == source)
        {
            self.close_block_menu(cx);
        }
    }

    pub(super) fn close_block_menu_for_replacement(
        &mut self,
        page: &PageId,
        cx: &mut Context<Self>,
    ) {
        if self
            .block_menu
            .as_ref()
            .is_some_and(|menu| &menu.page == page)
        {
            self.close_block_menu(cx);
        }
    }

    pub(super) fn close_block_menu_on_change(&mut self, change: &Changed, cx: &mut Context<Self>) {
        if self.block_menu.as_ref().is_some_and(|menu| {
            change.version > menu.opened_version
                && (change.pages.is_empty() || change.pages.contains(&menu.page))
        }) {
            self.close_block_menu(cx);
        }
    }

    fn block_menu_source_visible(&self, source: EntityId, window: &Window) -> bool {
        if self.jump.is_some() {
            return false;
        }
        if self.right_open
            && self
                .panes
                .iter()
                .any(|pane| pane.view.entity_id() == source && !pane.collapsed)
        {
            return true;
        }
        if !matches!(self.content, MainContent::Page) {
            return false;
        }
        if self.mode == ViewMode::Single {
            return self
                .stack
                .last()
                .is_some_and(|view| view.entity_id() == source);
        }
        self.stack
            .iter()
            .position(|view| view.entity_id() == source)
            .is_some_and(|i| {
                let g = self.geometry(window);
                let scroll = self.scroll_x.clamp(0., g.max_scroll());
                !g.off_screen(i, scroll) && !g.is_spine(i, scroll)
            })
    }

    pub(super) fn close_hidden_block_menu(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self
            .block_menu
            .as_ref()
            .is_some_and(|menu| !self.block_menu_source_visible(menu.source, window))
        {
            self.close_block_menu(cx);
        }
    }

    fn take_block_menu(&mut self, window: &Window, cx: &mut Context<Self>) -> Option<BlockMenu> {
        let menu = self.block_menu.take()?;
        cx.notify();
        self.block_menu_source_visible(menu.source, window)
            .then_some(menu)
    }

    fn copy_from_block_menu(&mut self, reference: bool, window: &Window, cx: &mut Context<Self>) {
        let Some(menu) = self.take_block_menu(window, cx) else {
            return;
        };
        if self.app.update(cx, |app, _| {
            live_block_kind(&mut app.store, &menu.page, &menu.block).is_some()
        }) {
            if reference {
                write_block_reference(&menu.block, cx);
            } else {
                cx.write_to_clipboard(ClipboardItem::new_string(menu.block.to_string()));
            }
        }
    }

    fn set_block_kind_from_menu(
        &mut self,
        kind: BlockKind,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some(menu) = self.take_block_menu(window, cx) else {
            return;
        };
        self.app.update(cx, |app, cx| {
            let current = live_block_kind(&mut app.store, &menu.page, &menu.block);
            if current.is_some_and(|current| current != kind) {
                app.set_block_kind(&menu.page, &menu.block, kind, false, cx);
            }
        });
    }

    pub(super) fn block_menu_overlay(
        &self,
        menu: &BlockMenu,
        th: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let reference = quiet_control("block-menu-copy-ref", "Copy block reference", th)
            .debug_selector(|| "block-menu-copy-ref".into())
            .on_click(cx.listener(|this, _, window, cx| {
                this.copy_from_block_menu(true, window, cx);
            }));
        let id = quiet_control("block-menu-copy-id", "Copy block ID", th)
            .debug_selector(|| "block-menu-copy-id".into())
            .on_click(cx.listener(|this, _, window, cx| {
                this.copy_from_block_menu(false, window, cx);
            }));
        let kinds = [
            ("block-menu-text", "Text", BlockKind::Bullet),
            ("block-menu-heading-1", "Heading 1", BlockKind::Heading(1)),
            ("block-menu-heading-2", "Heading 2", BlockKind::Heading(2)),
            ("block-menu-heading-3", "Heading 3", BlockKind::Heading(3)),
        ];
        let current = menu.kind;
        let items = kinds.into_iter().map(|(id, label, kind)| {
            quiet_control(id, label, th)
                .debug_selector(move || id.into())
                .flex()
                .items_center()
                .justify_between()
                .when(kind == current, |d| {
                    d.child(
                        div()
                            .debug_selector(move || format!("{id}-check"))
                            .child(icon(Icon::Check, ICON_SIZE, th.link)),
                    )
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_block_kind_from_menu(kind, window, cx);
                }))
        });
        let open = menu.clone();
        let popup = page_menu_surface("block-menu-popup", th)
            .child(reference)
            .child(id)
            .child(menu_divider(th))
            .children(items)
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, cx| this.close_block_menu(cx)),
            )
            .on_mouse_down_out(cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                if e.button == MouseButton::Right {
                    let open = open.clone();
                    let workspace = cx.entity().downgrade();
                    cx.defer(move |cx| {
                        cx.defer(move |cx| {
                            let _ = workspace.update(cx, |this, cx| {
                                if this.block_menu.as_ref() == Some(&open) {
                                    this.close_block_menu(cx);
                                }
                            });
                        });
                    });
                } else {
                    this.close_block_menu(cx);
                }
            }));
        deferred(
            anchored()
                .position(menu.position)
                .offset(point(px(MENU_OFFSET), px(MENU_OFFSET)))
                .child(popup),
        )
        .with_priority(1)
        .into_any_element()
    }
}

fn live_block_kind(store: &mut Store, page: &PageId, block: &BlockId) -> Option<BlockKind> {
    let state = store.page_state(page).ok()?;
    if state.meta.deleted_at.is_some() {
        return None;
    }
    state
        .block(block)
        .filter(|block| block.deleted_at.is_none())
        .map(|block| block.kind)
}
