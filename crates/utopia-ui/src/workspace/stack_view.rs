use gpui::{div, prelude::*, px, AnyElement, Context, Div, MouseDownEvent, Window};
use unicode_segmentation::UnicodeSegmentation;

use super::{tip, Tip, Workspace, SCROLL_ANIM, SPINE_MAX_GLYPHS};
use crate::appearance::{page_cards, PageCards};
use crate::icons::Icon;
use crate::motion::ease_out_cubic;
use crate::pane_stack::Geometry;
use crate::theme::{
    card, ghost_icon, theme, Theme, CARD_GAP, PANE_HEADER_HEIGHT, RADIUS_CARD, SPACING,
    SPINE_TITLE, SPINE_TITLE_TOP,
};

pub(super) fn in_card(content: impl IntoElement, th: &Theme) -> Div {
    div().size_full().pr(px(CARD_GAP)).pb(px(CARD_GAP)).child(
        card(div(), th.paper)
            .debug_selector(|| "page-card".into())
            .size_full()
            .overflow_hidden()
            .child(content),
    )
}

impl Workspace {
    fn step_scroll(&mut self, g: &Geometry, window: &mut Window) -> f32 {
        if let Some(a) = self.scroll_anim {
            let t = a.start.elapsed().as_secs_f32() / SCROLL_ANIM.as_secs_f32();
            if t >= 1. {
                self.scroll_x = a.to;
                self.scroll_anim = None;
            } else {
                self.scroll_x = a.from + (a.to - a.from) * ease_out_cubic(t);
                window.request_animation_frame();
            }
        }
        self.scroll_x = self.scroll_x.clamp(0., g.max_scroll());
        self.scroll_x
    }

    pub(super) fn render_panes(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let th = theme(cx).clone();
        let g = self.geometry(window);
        let s = self.step_scroll(&g, window);
        let separate = page_cards(cx) == PageCards::Separate;
        let gap = if separate { CARD_GAP } else { 0. };
        let sheet = g.viewport - CARD_GAP;
        let editing = self.editor.read(cx).target().map(|t| t.host);
        let mut row = div()
            .id("pane-scroller")
            .debug_selector(|| "pane-scroller".into())
            .relative()
            .size_full()
            .overflow_x_hidden()
            .on_scroll_wheel(cx.listener(Self::wheel));
        if !separate {
            row = row.child(
                card(div(), th.well)
                    .debug_selector(|| "page-card".into())
                    .absolute()
                    .top_0()
                    .left_0()
                    .bottom(px(CARD_GAP))
                    .w(px(sheet)),
            );
        }
        for i in 0..self.stack.len() {
            let view = self.stack[i].clone();
            let hosts_edit =
                editing == Some(view.entity_id()) || view.read(cx).holds_focus(window, cx);
            if g.off_screen(i, s) && !hosts_edit {
                continue;
            }
            let left = g.left(i, s);
            let shown = g.visible(i, s).min(g.viewport - left);
            let width = (shown - gap).min(sheet - left).max(0.);
            let spine = g.is_spine(i, s);
            let mut face = div()
                .debug_selector(move || format!("stack-card-{i}"))
                .absolute()
                .top_0()
                .left_0()
                .bottom(px(CARD_GAP))
                .w(px(width))
                .overflow_hidden();
            face = if separate {
                card(face, if spine { th.well } else { th.paper })
            } else {
                let (first, last) = (left <= 0., left + width >= sheet - 0.5);
                face.bg(if spine { th.well } else { th.paper })
                    .when(first, |d| d.rounded_l(px(RADIUS_CARD)))
                    .when(last, |d| d.rounded_r(px(RADIUS_CARD)))
                    .when(!last, |d| d.border_r_1().border_color(th.line))
            };
            if !spine || hosts_edit {
                face = face.child(
                    div()
                        .w(px(g.pane - CARD_GAP))
                        .h_full()
                        .flex()
                        .flex_col()
                        .child(self.pane_header(i, &th, cx))
                        .child(div().flex_1().min_h_0().child(view)),
                );
            }
            if spine {
                face = face.child(self.spine(i, width, &th, cx));
            }
            if self.key_focus && self.focused == i {
                face = face.child(
                    div()
                        .debug_selector(move || format!("stack-focus-{i}"))
                        .absolute()
                        .inset_0()
                        .when(separate, |d| d.rounded(px(RADIUS_CARD)))
                        .border_2()
                        .border_color(th.link),
                );
            }
            row = row.child(
                div()
                    .debug_selector(move || format!("stack-pane-{i}"))
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(left))
                    .w(px(g.pane))
                    .occlude()
                    .on_scroll_wheel(cx.listener(Self::wheel))
                    .capture_any_mouse_down(cx.listener(
                        move |this, _: &MouseDownEvent, window, cx| {
                            if this.focused != i || this.key_focus {
                                this.set_focus(i, window, cx);
                                this.key_focus = false;
                            }
                        },
                    ))
                    .child(face),
            );
        }
        row.into_any_element()
    }

    fn pane_header(&self, i: usize, th: &Theme, cx: &mut Context<Self>) -> AnyElement {
        div()
            .h(px(PANE_HEADER_HEIGHT))
            .flex_none()
            .flex()
            .items_center()
            .justify_end()
            .px(px(SPACING[1]))
            .when(i > 0, |d| {
                d.child(
                    ghost_icon(("stack-close", i), Icon::Close, th)
                        .debug_selector(move || format!("stack-close-{i}"))
                        .tooltip(tip("Close pane"))
                        .on_click(
                            cx.listener(move |this, _, window, cx| this.close_pane(i, window, cx)),
                        ),
                )
            })
            .into_any_element()
    }

    fn spine(&self, i: usize, w: f32, th: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let title = self.entry_title(i, cx);
        let label = title.clone();
        let glyphs = title
            .graphemes(true)
            .take(SPINE_MAX_GLYPHS)
            .map(|g| {
                if g.trim().is_empty() {
                    div().h(px(SPINE_TITLE.line / 2.)).into_any_element()
                } else {
                    div().child(g.to_string()).into_any_element()
                }
            })
            .collect::<Vec<_>>();
        div()
            .id(("stack-spine", i))
            .debug_selector(move || format!("stack-spine-{i}"))
            .absolute()
            .top_0()
            .left_0()
            .bottom_0()
            .w(px(w))
            .overflow_hidden()
            .rounded(px(RADIUS_CARD))
            .flex()
            .flex_col()
            .items_center()
            .pt(px(SPINE_TITLE_TOP))
            .bg(th.well)
            .cursor_pointer()
            .hover(|d| d.bg(th.hover))
            .text_size(px(SPINE_TITLE.size))
            .line_height(px(SPINE_TITLE.line))
            .font_weight(SPINE_TITLE.weight)
            .text_color(th.ink_2)
            .children(glyphs)
            .tooltip(move |_, cx| cx.new(|_| Tip::new(label.clone())).into())
            .on_click(cx.listener(move |this, _, window, cx| this.open_spine(i, window, cx)))
            .into_any_element()
    }
}
