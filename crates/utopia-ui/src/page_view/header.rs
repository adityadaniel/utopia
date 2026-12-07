use std::collections::HashSet;

use chrono::NaiveDate;
use gpui::{
    anchored, deferred, div, point, prelude::*, px, AnyElement, Context, Corner, SharedString,
    Window,
};
use utopia_core::PageKind;

use super::model::Invalidation;
use super::{PageView, PageViewEvent};
use crate::line_input::{LineInput, LineInputEvent};
use crate::pane_stack::Click;
use crate::theme::{
    menu_divider, page_menu_surface, quiet_control, quiet_danger, theme, CONTENT_PADDING_X,
    MENU_OFFSET,
};

impl PageView {
    pub fn start_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.header.kind == PageKind::Daily || self.zoom().is_some() {
            self.show_calendar = !self.show_calendar;
            if let Some(d) = self.header.date {
                self.calendar_month = d;
            }
            cx.notify();
            return;
        }
        let title = self.header.title.clone();
        let input = cx.new(|cx| {
            let mut i = LineInput::new("Page title", cx);
            i.set_text(&title, cx);
            i
        });
        let sub = cx.subscribe_in(
            &input,
            window,
            |this, input, e: &LineInputEvent, window, cx| match e {
                LineInputEvent::Submit { .. } => {
                    let text = input.read(cx).text().to_string();
                    this.finish_rename(&text, window, cx);
                }
                LineInputEvent::Cancel => {
                    this.rename = None;
                    cx.notify();
                }
                _ => {}
            },
        );
        self._subs.push(sub);
        input.update(cx, |i, _| i.focus(window));
        self.rename = Some(input);
        cx.notify();
    }

    pub(super) fn finish_rename(
        &mut self,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.rename = None;
        let Some(page) = self.page() else {
            return;
        };
        let survivor = self.app.update(cx, |app, cx| {
            let r = app.store.rename_page(&page, text);
            let s = app.report(r);
            app.changed(vec![page.clone()], true, cx);
            s
        });
        match survivor {
            Some(s) if s != page => cx.emit(PageViewEvent::Open {
                page: s,
                zoom: None,
                focus: None,
                sidebar: false,
                click: Click::Plain,
                replace: true,
            }),
            _ => {
                self.cycle.invalidate(Invalidation::rows());
                cx.notify();
            }
        }
    }

    pub(super) fn pick_date(
        &mut self,
        d: NaiveDate,
        sidebar: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_calendar = false;
        let page = self.app.update(cx, |app, cx| {
            let r = app.store.draft_daily(d);
            let p = app.report(r);
            app.changed(Vec::new(), false, cx);
            p
        });
        if let Some(page) = page {
            self.emit_open(page, None, None, sidebar, w, cx);
        }
    }

    pub(super) fn shift_month(&mut self, delta: i32, cx: &mut Context<Self>) {
        self.calendar_month = crate::calendar::shift_month(self.calendar_month, delta);
        cx.notify();
    }

    pub(crate) fn page_action(&mut self, action: &str, cx: &mut Context<Self>) {
        let Some(page) = self.page() else {
            return;
        };
        self.editor.update(cx, |e, cx| e.end(cx));
        self.app.update(cx, |app, cx| {
            let r = match action {
                "delete" => app.store.delete_page(&page).map(|_| ()),
                "restore" => app.store.restore_page(&page).map(|_| ()),
                "rewrite" => app.store.rewrite_references(&page).map(|_| ()),
                _ => Ok(()),
            };
            app.report(r);
            app.changed(Vec::new(), true, cx);
        });
        self.cycle.invalidate(Invalidation::rows());
        cx.notify();
    }

    pub(crate) fn export_graph(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Export".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            let Some(dir) = paths.into_iter().next() else {
                return;
            };
            let snapshot = match this
                .update_in(cx, |this, _, cx| {
                    this.app.update(cx, |app, _| app.store.export_snapshot())
                })
                .ok()
            {
                Some(Ok(snapshot)) => snapshot,
                Some(Err(e)) => {
                    let _ = this.update_in(cx, |this, _, cx| {
                        this.app.update(cx, |app, cx| {
                            app.last_error = Some(e.to_string());
                            cx.notify();
                        });
                    });
                    return;
                }
                None => return,
            };
            let exported = cx
                .background_executor()
                .spawn(async move { utopia_store::write_export(&snapshot, &dir).map(|n| (n, dir)) })
                .await;
            let _ = this.update_in(cx, |this, _, cx| {
                this.app.update(cx, |app, cx| {
                    let dir = exported.as_ref().ok().map(|(_, d)| d.clone());
                    if let Some(n) = app.report(exported.map(|(n, _)| n)) {
                        if let Some(dir) = dir {
                            app.notice = Some(format!("Exported {n} pages to {}", dir.display()));
                        }
                    }
                    app.changed(Vec::new(), false, cx);
                });
            });
        })
        .detach();
    }

    pub(super) fn button(
        &self,
        id: &'static str,
        label: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let th = theme(cx).clone();
        quiet_control(id, label, &th)
    }

    pub(super) fn page_menu_popup(&self, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let th = theme(cx).clone();
        let graph = quiet_control("page-menu-graph", "Open in graph", &th)
            .debug_selector(|| "page-menu-graph".into())
            .on_click(cx.listener(|this, _, _, cx| {
                this.page_menu = false;
                this.request_open_graph(cx);
                cx.notify();
            }));
        let export = quiet_control("page-menu-export", "Export", &th)
            .debug_selector(|| "page-menu-export".into())
            .on_click(cx.listener(|this, _, window, cx| {
                this.page_menu = false;
                this.export_graph(window, cx);
            }));
        let rename = (self.header.kind != PageKind::Daily).then(|| {
            quiet_control("page-menu-rename", "Rename", &th)
                .debug_selector(|| "page-menu-rename".into())
                .on_click(cx.listener(|this, _, window, cx| {
                    this.page_menu = false;
                    this.start_rename(window, cx);
                }))
        });
        let rewrite =
            (!self.header.aliases.is_empty() && self.header.kind == PageKind::Page).then(|| {
                quiet_control("page-menu-rewrite", "Rewrite references", &th)
                    .debug_selector(|| "page-menu-rewrite".into())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.page_menu = false;
                        this.page_action("rewrite", cx);
                    }))
            });
        let pin = self.page().map(|page| {
            let pinned = crate::appearance::is_pinned(cx, &page);
            quiet_control(
                "page-menu-pin",
                if pinned {
                    "Unpin from sidebar"
                } else {
                    "Pin to sidebar"
                },
                &th,
            )
            .debug_selector(|| "page-menu-pin".into())
            .on_click(cx.listener(move |this, _, _, cx| {
                this.page_menu = false;
                cx.emit(PageViewEvent::TogglePin { page: page.clone() });
            }))
        });
        let delete = quiet_danger("page-menu-delete", "Delete page", &th)
            .debug_selector(|| "page-menu-delete".into())
            .on_click(cx.listener(|this, _, _, cx| {
                this.page_menu = false;
                this.page_action("delete", cx);
            }));
        page_menu_surface("page-menu-popup", &th)
            .child(graph.w_full().justify_start())
            .child(export.w_full().justify_start())
            .children(rename.map(|r| r.w_full().justify_start()))
            .children(rewrite.map(|r| r.w_full().justify_start()))
            .children(pin.map(|p| p.w_full().justify_start()))
            .child(menu_divider(&th))
            .child(delete.w_full().justify_start())
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.page_menu = false;
                cx.notify();
            }))
    }

    pub(super) fn render_header(&self, cx: &mut Context<Self>) -> AnyElement {
        let th = theme(cx).clone();
        let h = self.header.clone();
        let mut col = div()
            .flex()
            .flex_col()
            .gap_1()
            .px(px(if self.compact {
                crate::theme::SPACING[3]
            } else {
                CONTENT_PADDING_X
            }))
            .pt(px(if self.compact {
                crate::theme::SPACING[3]
            } else {
                self.pad_top(true)
            }))
            .pb_2();
        if h.missing {
            return col
                .child(
                    div()
                        .text_color(th.muted)
                        .child("This page no longer exists."),
                )
                .into_any_element();
        }
        let top = div()
            .flex()
            .items_center()
            .gap_1()
            .when(self.compact && self.close, |d| {
                d.child(
                    self.button("close", "✕", cx)
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(PageViewEvent::Close))),
                )
            })
            .when(h.kind == PageKind::Daily, |d| {
                d.child(self.button("prev-day", "‹", cx).on_click(cx.listener(
                    |this, e: &gpui::ClickEvent, w, cx| {
                        if let Some(date) = this.header.date {
                            this.pick_date(
                                date.pred_opt().unwrap_or(date),
                                e.modifiers().shift,
                                w,
                                cx,
                            );
                        }
                    },
                )))
                .child(self.button("next-day", "›", cx).on_click(cx.listener(
                    |this, e: &gpui::ClickEvent, w, cx| {
                        if let Some(date) = this.header.date {
                            this.pick_date(
                                date.succ_opt().unwrap_or(date),
                                e.modifiers().shift,
                                w,
                                cx,
                            );
                        }
                    },
                )))
            })
            .child(div().flex_1())
            .when(h.deleted, |d| {
                d.child(
                    self.button("restore", "Restore from trash", cx)
                        .on_click(cx.listener(|this, _, _, cx| this.page_action("restore", cx))),
                )
            });
        col = col.child(top);
        if !h.zoom_path.is_empty() {
            let mut crumbs = div()
                .flex()
                .flex_wrap()
                .gap_1()
                .text_size(px(crate::theme::BODY_SIZE))
                .text_color(th.muted);
            crumbs = crumbs.child(
                div()
                    .id("crumb-page")
                    .cursor_pointer()
                    .hover(|s| s.text_color(th.link))
                    .child(h.title.clone())
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(p) = this.page() {
                            this.editor.update(cx, |e, cx| e.end(cx));
                            this.open(p, None, cx);
                        }
                    })),
            );
            let last = h.zoom_path.len() - 1;
            for (i, (id, text)) in h.zoom_path.iter().enumerate() {
                let id = id.clone();
                let label: String = text.chars().take(40).collect();
                crumbs = crumbs.child("›").child(
                    div()
                        .id(("crumb", i))
                        .cursor_pointer()
                        .when(i == last, |d| d.text_color(th.ink))
                        .hover(|s| s.text_color(th.link))
                        .child(if label.is_empty() {
                            "(empty)".to_string()
                        } else {
                            label
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(p) = this.page() {
                                this.editor.update(cx, |e, cx| e.end(cx));
                                this.open(p, Some(id.clone()), cx);
                            }
                        })),
                );
            }
            col = col.child(crumbs);
        }
        let title_text = if self.zoom().is_some() {
            h.zoom_path
                .last()
                .map(|(_, t)| t.clone())
                .unwrap_or_default()
        } else {
            h.title.clone()
        };
        let title_el: AnyElement = match &self.rename {
            Some(input) => div()
                .text_size(px(self.page_title_role().size))
                .line_height(px(self.page_title_role().line))
                .border_b_1()
                .border_color(th.link)
                .child(input.clone())
                .into_any_element(),
            None => div()
                .id("title")
                .debug_selector(|| "page-title".into())
                .text_size(px(self.page_title_role().size))
                .line_height(px(self.page_title_role().line))
                .font_weight(self.page_title_role().weight)
                .text_color(if h.deleted { th.muted } else { th.ink })
                .cursor_pointer()
                .child(if title_text.is_empty() {
                    "Untitled".to_string()
                } else {
                    title_text
                })
                .on_click(cx.listener(|this, _, window, cx| this.start_rename(window, cx)))
                .into_any_element(),
        };
        col = col.child(title_el);
        if self.zoom().is_none() && !h.deleted && self.compact && !h.draft {
            col = col.child(
                div()
                    .debug_selector(|| "page-toolbar".into())
                    .flex()
                    .items_center()
                    .justify_end()
                    .child(
                        div()
                            .relative()
                            .child(
                                self.button("pane-page-menu", "···", cx)
                                    .debug_selector(|| "pane-page-menu".into())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.page_menu = !this.page_menu;
                                        cx.notify();
                                    })),
                            )
                            .children(self.page_menu.then(|| {
                                deferred(
                                    anchored()
                                        .anchor(Corner::TopRight)
                                        .offset(point(px(0.), px(MENU_OFFSET)))
                                        .child(self.page_menu_popup(cx)),
                                )
                                .with_priority(1)
                            })),
                    ),
            );
        }
        if self.show_calendar {
            let today = self.app.read(cx).store.today();
            let existing: HashSet<NaiveDate> = HashSet::new();
            col = col.child(
                div()
                    .w(px(crate::theme::CALENDAR_PANEL_WIDTH))
                    .p_2()
                    .border_1()
                    .border_color(th.line)
                    .rounded(px(crate::theme::RADIUS_CONTROL))
                    .child(crate::calendar::render(
                        cx,
                        self.calendar_month,
                        today,
                        &existing,
                        Self::pick_date,
                        Self::shift_month,
                    )),
            );
        }
        if self.zoom().is_none() && !h.deleted {
            col = col.child(self.render_properties(cx));
        }
        col.into_any_element()
    }

    pub(super) fn start_alias(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| LineInput::new("New alias", cx));
        let sub = cx.subscribe_in(
            &input,
            window,
            |this, input, e: &LineInputEvent, _, cx| match e {
                LineInputEvent::Submit { .. } => {
                    let text = input.read(cx).text().to_string();
                    this.alias_input = None;
                    if let Some(page) = this.page() {
                        this.app.update(cx, |app, cx| {
                            let r = app.store.add_alias(&page, &text);
                            if let Err(e) = &r {
                                app.last_error = Some(e.to_string());
                            }
                            app.changed(vec![page.clone()], true, cx);
                        });
                    }
                    this.cycle.invalidate(Invalidation::rows());
                    cx.notify();
                }
                LineInputEvent::Cancel => {
                    this.alias_input = None;
                    cx.notify();
                }
                _ => {}
            },
        );
        self._subs.push(sub);
        input.update(cx, |i, _| i.focus(window));
        self.alias_input = Some(input);
        cx.notify();
    }

    pub(super) fn remove_alias(&mut self, alias: &str, cx: &mut Context<Self>) {
        let Some(page) = self.page() else {
            return;
        };
        self.app.update(cx, |app, cx| {
            let r = app.store.remove_alias(&page, alias);
            app.report(r);
            app.changed(vec![page.clone()], true, cx);
        });
        self.cycle.invalidate(Invalidation::rows());
        cx.notify();
    }
}
