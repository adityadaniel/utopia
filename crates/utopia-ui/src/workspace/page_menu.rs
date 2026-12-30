use gpui::{anchored, deferred, div, prelude::*, px, AnyElement, Context};

use super::{tip, Workspace};
use crate::icons::Icon;
use crate::pane_stack::ViewMode;
use crate::theme::{
    chrome_icon, menu_divider, page_menu_surface, quiet_control, quiet_danger, theme, MENU_OFFSET,
};

impl Workspace {
    pub(super) fn page_menu_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let th = theme(cx).clone();
        let open = self.page_menu;
        div()
            .relative()
            .child(
                chrome_icon("page-menu", Icon::More, &th)
                    .debug_selector(|| "page-menu".into())
                    .tooltip(tip("Page actions"))
                    .when(open, |d| d.bg(th.frame.selected))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.page_menu = !this.page_menu;
                        cx.notify();
                    })),
            )
            .children(open.then(|| {
                deferred(
                    anchored()
                        .anchor(gpui::Corner::TopRight)
                        .offset(gpui::point(px(0.), px(MENU_OFFSET)))
                        .child(self.page_menu_popup(cx)),
                )
                .with_priority(1)
            }))
            .into_any_element()
    }

    fn page_menu_popup(&self, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let th = theme(cx).clone();
        let kind = self.current().read(cx).page_kind();
        let has_aliases = self.current().read(cx).has_aliases();
        let graph = quiet_control("page-menu-graph", "Open in graph", &th)
            .debug_selector(|| "page-menu-graph".into())
            .on_click(cx.listener(|this, _, _, cx| {
                this.page_menu = false;
                this.current().update(cx, |m, cx| m.request_open_graph(cx));
                cx.notify();
            }));
        let export = quiet_control("page-menu-export", "Export", &th)
            .debug_selector(|| "page-menu-export".into())
            .on_click(cx.listener(|this, _, window, cx| {
                this.page_menu = false;
                this.current()
                    .update(cx, |m, cx| m.export_graph(window, cx));
                cx.notify();
            }));
        let import = quiet_control("page-menu-import", "Import Markdown folder…", &th)
            .debug_selector(|| "page-menu-import".into())
            .on_click(cx.listener(|this, _, window, cx| {
                this.page_menu = false;
                this.current()
                    .update(cx, |m, cx| m.import_folder(window, cx));
                cx.notify();
            }));
        let rename = (kind != utopia_core::PageKind::Daily).then(|| {
            quiet_control("page-menu-rename", "Rename", &th)
                .debug_selector(|| "page-menu-rename".into())
                .on_click(cx.listener(|this, _, window, cx| {
                    this.page_menu = false;
                    this.current()
                        .update(cx, |m, cx| m.start_rename(window, cx));
                    cx.notify();
                }))
        });
        let rewrite = (has_aliases && kind == utopia_core::PageKind::Page).then(|| {
            quiet_control("page-menu-rewrite", "Rewrite references", &th)
                .debug_selector(|| "page-menu-rewrite".into())
                .on_click(cx.listener(|this, _, _, cx| {
                    this.page_menu = false;
                    this.current()
                        .update(cx, |m, cx| m.page_action("rewrite", cx));
                    cx.notify();
                }))
        });
        let delete = quiet_danger("page-menu-delete", "Delete page", &th)
            .debug_selector(|| "page-menu-delete".into())
            .on_click(cx.listener(|this, _, _, cx| {
                this.page_menu = false;
                this.current()
                    .update(cx, |m, cx| m.page_action("delete", cx));
                cx.notify();
            }));
        let close = (self.mode == ViewMode::Panes).then(|| {
            quiet_control("page-menu-close", "Close pane", &th)
                .debug_selector(|| "page-menu-close".into())
                .on_click(cx.listener(|this, _, window, cx| {
                    this.page_menu = false;
                    this.close_pane(this.focused, window, cx);
                    cx.notify();
                }))
        });
        page_menu_surface("page-menu-popup", &th)
            .children(close.map(|c| c.w_full().justify_start()))
            .child(graph.w_full().justify_start())
            .child(export.w_full().justify_start())
            .child(import.w_full().justify_start())
            .children(rename.map(|r| r.w_full().justify_start()))
            .children(rewrite.map(|r| r.w_full().justify_start()))
            .child(menu_divider(&th))
            .child(delete.w_full().justify_start())
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.page_menu = false;
                cx.notify();
            }))
    }
}
