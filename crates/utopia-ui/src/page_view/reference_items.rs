use gpui::{div, prelude::*, px, AnyElement, Context};

use super::model::{Invalidation, Item};
use super::references::scheduled_label;
use super::{open_event, PageView};
use crate::icons::{icon, Icon};
use crate::theme::{quiet_control, PAGE_REFS_GAP, ROW_HOVER_BLEED, UNLINKED_ROW_HEIGHT};

impl PageView {
    pub(super) fn render_ref_item(
        &mut self,
        ix: usize,
        item: Item,
        th: &crate::theme::Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match item {
            Item::RefsHeader {
                title,
                count,
                date,
                collapsed,
                scheduled,
            } => {
                let th = th.clone();
                let mut header = div()
                    .id(("refs-header", ix))
                    .debug_selector(|| "refs-header".into())
                    .mx(px(self.refs_pad()))
                    .mt(px(if self.is_journal() {
                        crate::theme::SPACING[5]
                    } else {
                        PAGE_REFS_GAP
                    }))
                    .bg(th.well)
                    .border_1()
                    .border_color(th.line)
                    .when(collapsed, |d| d.rounded(px(crate::theme::RADIUS_PANEL)))
                    .when(!collapsed, |d| {
                        d.rounded_t(px(crate::theme::RADIUS_PANEL)).border_b_0()
                    })
                    .px(px(crate::theme::SPACING[3]))
                    .py(px(crate::theme::SPACING[2]))
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_size(px(crate::theme::UI.size))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(th.ink);
                match date {
                    Some(date) => {
                        let iso = utopia_core::date::iso(date);
                        header = header
                            .cursor_pointer()
                            .hover(|d| d.bg(th.hover))
                            .child(
                                div()
                                    .debug_selector(move || {
                                        format!(
                                            "refs-state-{iso}-{}",
                                            if collapsed { "closed" } else { "open" }
                                        )
                                    })
                                    .child(icon(
                                        if collapsed {
                                            Icon::ChevronRight
                                        } else {
                                            Icon::ChevronDown
                                        },
                                        crate::icons::ICON_SIZE,
                                        th.ink_3,
                                    )),
                            )
                            .child(div().debug_selector(|| "refs-title".into()).child(title))
                            .child(
                                crate::theme::count_chip(count, &th)
                                    .debug_selector(move || format!("refs-count-{count}")),
                            )
                            .when(scheduled, |d| d.child(scheduled_label(&th)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.collapsed_ref_days.remove(&date) {
                                    this.collapsed_ref_days.insert(date);
                                }
                                this.cycle.invalidate(Invalidation::rows());
                                cx.notify();
                            }));
                    }
                    None => {
                        header = header
                            .child(div().debug_selector(|| "refs-title".into()).child(title))
                            .child(
                                crate::theme::count_chip(count, &th)
                                    .debug_selector(move || format!("refs-count-{count}")),
                            )
                            .when(scheduled, |d| d.child(scheduled_label(&th)))
                            .child(div().flex_1())
                            .child({
                                let open = self.controls_shown();
                                crate::theme::ghost_icon("refs-filter-button", Icon::Filter, &th)
                                    .tooltip(crate::workspace::tip("Filter references"))
                                    .debug_selector(move || {
                                        format!(
                                            "refs-filter-button-{}",
                                            if open { "open" } else { "closed" }
                                        )
                                    })
                                    .when(open, |d| d.bg(th.selected))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        if this.controls_shown() && !this.filtering() {
                                            this.controls_open = false;
                                            this.controls_menu = None;
                                        } else {
                                            this.controls_open = true;
                                            this.filter.update(cx, |f, _| f.focus(window));
                                        }
                                        this.cycle.invalidate(Invalidation::rows());
                                        cx.notify();
                                    }))
                            });
                    }
                }
                header.into_any_element()
            }
            Item::UnlinkedEnd => div()
                .debug_selector(|| "unlinked-end".into())
                .mx(px(self.refs_pad()))
                .h(px(2. * crate::theme::RADIUS_PANEL))
                .bg(th.well)
                .border_l_1()
                .border_r_1()
                .border_b_1()
                .border_color(th.line)
                .rounded_b(px(crate::theme::RADIUS_PANEL))
                .into_any_element(),
            Item::RefsEnd => div()
                .debug_selector(|| "refs-end".into())
                .mx(px(self.refs_pad()))
                .h(px(crate::theme::RADIUS_CHIP / 2.0))
                .bg(th.well)
                .border_l_1()
                .border_r_1()
                .border_b_1()
                .border_color(th.line)
                .rounded_b(px(crate::theme::RADIUS_PANEL))
                .into_any_element(),
            Item::RefsControls => div()
                .mx(px(self.refs_pad()))
                .bg(th.well)
                .border_l_1()
                .border_r_1()
                .border_color(th.line)
                .child(self.render_controls(cx))
                .into_any_element(),
            Item::GroupHeader { page, count, first } => {
                let id = page.id.clone();
                div()
                    .id(("group", ix))
                    .flex()
                    .items_center()
                    .mx(px(self.refs_pad()))
                    .bg(th.well)
                    .border_l_1()
                    .border_r_1()
                    .border_color(th.line)
                    .when(!first, |d| d.border_t_1())
                    .px(px(crate::theme::SPACING[4]))
                    .pt(px(if first {
                        crate::theme::SPACING[0]
                    } else {
                        crate::theme::SPACING[2]
                    }))
                    .cursor_pointer()
                    .hover(|s| s.bg(th.hover))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .items_center()
                            .child(
                                div()
                                    .debug_selector(|| format!("group-title-{ix}"))
                                    .text_size(px(crate::theme::UI.size))
                                    .line_height(px(crate::theme::UI.line))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(th.ink)
                                    .child(page.title.clone()),
                            )
                            .when(count > 1, |d| {
                                d.child(
                                    crate::theme::count_chip(count, th)
                                        .debug_selector(|| format!("group-count-{ix}-{count}")),
                                )
                            }),
                    )
                    .on_click(cx.listener(move |this, e: &gpui::ClickEvent, _, cx| {
                        this.editor.update(cx, |ed, cx| ed.end(cx));
                        cx.emit(open_event(id.clone(), None, None, &e.modifiers()));
                    }))
                    .into_any_element()
            }
            Item::Hit {
                panel,
                hit,
                children,
                hidden,
                day_title,
            } => {
                let th = th.clone();
                let editing = self.in_place(&panel, &hit, &children, cx);
                div()
                    .mx(px(self.refs_pad()))
                    .bg(th.well)
                    .border_l_1()
                    .border_r_1()
                    .border_color(th.line)
                    .child(crate::reference::reference_row(
                        "hit",
                        ix,
                        crate::reference::RefRow {
                            hit: &hit,
                            children: &children,
                            hidden,
                            editing,
                        },
                        &th,
                        &self.app.read(cx).store,
                        &day_title
                            .map(|t| vec![utopia_core::title::normalize_title(&t)])
                            .unwrap_or_else(|| self.self_titles.clone()),
                        crate::theme::SPACING[4],
                        cx.entity(),
                    ))
                    .into_any_element()
            }
            Item::More {
                page,
                title,
                hidden,
            } => div()
                .mx(px(self.refs_pad()))
                .bg(th.well)
                .border_l_1()
                .border_r_1()
                .border_color(th.line)
                .px(px(crate::theme::SPACING[4] - ROW_HOVER_BLEED))
                .pt(px(crate::theme::SPACING[0]))
                .pb(px(crate::theme::SPACING[1]))
                .child(
                    div()
                        .id(("more", ix))
                        .debug_selector(move || format!("group-more-{hidden}"))
                        .h(px(crate::theme::GHOST_TEXT_HEIGHT))
                        .px(px(ROW_HOVER_BLEED))
                        .flex()
                        .items_center()
                        .gap_1()
                        .rounded(px(crate::theme::RADIUS_CONTROL))
                        .text_size(px(crate::theme::SMALL.size))
                        .text_color(th.ink_3)
                        .cursor_pointer()
                        .hover(|s| s.bg(th.hover).text_color(th.ink))
                        .child(icon(Icon::ChevronDown, crate::icons::ICON_SIZE, th.ink_3))
                        .child(format!("Show {hidden} more from {title}"))
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.set_expanded(page.clone(), cx)),
                        ),
                )
                .into_any_element(),
            Item::NoRefs => div()
                .mx(px(self.refs_pad()))
                .bg(th.well)
                .border_l_1()
                .border_r_1()
                .border_color(th.line)
                .px(px(crate::theme::SPACING[4]))
                .pb_6()
                .text_size(px(crate::theme::BODY_SIZE))
                .text_color(th.muted)
                .child("No linked references yet.")
                .into_any_element(),
            Item::UnlinkedHeader { count, open } => div()
                .id("unlinked-header")
                .debug_selector(|| "unlinked-header".into())
                .mt(px(crate::theme::SPACING[1]))
                .mb(px(crate::theme::SPACING[3]))
                .mx(px(self.refs_pad()))
                .h(px(UNLINKED_ROW_HEIGHT))
                .px(px(crate::theme::SPACING[3]))
                .bg(th.well)
                .border_1()
                .border_color(th.line)
                .rounded_t(px(crate::theme::RADIUS_CHIP / 2.0))
                .when(!open, |d| d.rounded_b(px(crate::theme::RADIUS_PANEL)))
                .when(open, |d| d.border_b_0())
                .flex()
                .items_center()
                .gap_2()
                .text_size(px(crate::theme::UI.size))
                .text_color(th.ink)
                .cursor_pointer()
                .hover(|s| s.bg(th.hover))
                .child(
                    div()
                        .debug_selector(move || format!("unlinked-arrow-{open}"))
                        .child(icon(
                            if open {
                                crate::icons::Icon::ChevronDown
                            } else {
                                crate::icons::Icon::ChevronRight
                            },
                            crate::icons::ICON_SIZE,
                            th.ink_3,
                        )),
                )
                .child(
                    div()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child("Unlinked references"),
                )
                .children(count.map(|c| {
                    crate::theme::count_chip(c, th)
                        .debug_selector(move || format!("unlinked-count-{c}"))
                }))
                .child(div().flex_1())
                .children(count.filter(|c| *c > 0).map(|_| {
                    quiet_control("link-all", "Link all", th)
                        .debug_selector(|| "link-all".into())
                        .on_click(cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.promote_all(cx);
                        }))
                }))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.unlinked_open = !this.unlinked_open;
                    if this.unlinked_open {
                        this.refresh_unlinked(cx);
                    }
                    this.cycle.invalidate(Invalidation::rows());
                    cx.notify();
                }))
                .into_any_element(),
            Item::Mention(m) => {
                let th2 = th.clone();
                let highlight = gpui::HighlightStyle {
                    background_color: Some(th2.highlight_bg),
                    ..Default::default()
                };
                let m2 = m.clone();
                div()
                    .id(("mention", ix))
                    .debug_selector(|| format!("mention-{ix}"))
                    .mx(px(self.refs_pad()))
                    .bg(th.well)
                    .border_l_1()
                    .border_r_1()
                    .border_color(th.line)
                    .px(px(crate::theme::SPACING[4]))
                    .py_1()
                    .flex()
                    .items_start()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_size(px(crate::theme::CAPTION_SIZE))
                                    .text_color(th.link)
                                    .child(m.page_title.clone()),
                            )
                            .child(
                                div()
                                    .debug_selector(move || format!("mention-text-{ix}"))
                                    .text_size(px(crate::theme::REFERENCE.size))
                                    .line_height(px(crate::theme::REFERENCE.line))
                                    .text_color(th.ink_2)
                                    .child(self.render_rich_with(
                                        &m.text,
                                        &m.block,
                                        None,
                                        crate::theme::REFERENCE.line,
                                        0,
                                        Some((m.range.clone(), highlight)),
                                        false,
                                        cx,
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .id(("link-mention", ix))
                            .debug_selector(|| format!("link-{ix}"))
                            .px_2()
                            .rounded(px(crate::theme::RADIUS_CHIP))
                            .text_size(px(crate::theme::CAPTION_SIZE))
                            .text_color(th.link)
                            .border_1()
                            .border_color(th.line)
                            .cursor_pointer()
                            .hover(|s| s.bg(th2.hover))
                            .child("Link")
                            .on_click(cx.listener(move |this, _, _, cx| this.promote(&m2, cx))),
                    )
                    .into_any_element()
            }
            Item::NoMentions => div()
                .debug_selector(|| "unlinked-empty".into())
                .mx(px(self.refs_pad()))
                .bg(th.well)
                .border_l_1()
                .border_r_1()
                .border_color(th.line)
                .px(px(crate::theme::SPACING[4]))
                .py_1()
                .text_size(px(crate::theme::CAPTION_SIZE))
                .text_color(th.muted)
                .child("No unlinked mentions")
                .into_any_element(),
            _ => unreachable!("non-reference item passed to render_ref_item"),
        }
    }
}
