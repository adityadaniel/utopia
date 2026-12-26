use gpui::{div, prelude::*, px, AnyElement, Context, Div, MouseDownEvent, Window};

use super::{tip, Tip, Workspace, SCROLL_ANIM};
use crate::appearance::{page_cards, PageCards};
use crate::icons::Icon;
use crate::motion::ease_out_cubic;
use crate::pane_stack::Geometry;
use crate::theme::{
    card, float_shadow, ghost_icon, theme, Float, Theme, CARD_GAP, PANE_HEADER_HEIGHT, PANE_SPINE,
    RADIUS_CARD, SPACING, SPINE_TITLE_TOP, TOP_BAR_MIN_HEIGHT,
};
use crate::turned::turned;

const SPINE_FADE: f32 = 40.;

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
                    .w(px(g.viewport)),
            );
        }
        for i in 0..self.stack.len() {
            let view = self.stack[i].clone();
            let hosts_edit =
                editing == Some(view.entity_id()) || view.read(cx).holds_focus(window, cx);
            let left = g.left(i, s);
            let shown = g.visible(i, s);
            let last = i + 1 == self.stack.len();
            let mut width = shown;
            let mut ends = last;
            if separate {
                let whole = g.pane + if last { 0. } else { RADIUS_CARD };
                ends = last || left + whole >= g.viewport;
                width = whole.min(g.viewport - left);
            }
            let spine = g.is_spine(i, s);
            let clear = ((shown - g.threshold) / SPINE_FADE).clamp(0., 1.);
            let mut face = div()
                .debug_selector(move || format!("stack-card-{i}"))
                .absolute()
                .top_0()
                .left_0()
                .bottom(px(CARD_GAP))
                .w(px(width))
                .bg(th.paper)
                .overflow_hidden();
            face = if separate {
                face.rounded_l(px(RADIUS_CARD))
                    .when(ends, |d| d.rounded_r(px(RADIUS_CARD)))
            } else {
                let (first, end) = (left <= 0., left + width >= g.viewport - 0.5);
                face.when(first, |d| d.rounded_l(px(RADIUS_CARD)))
                    .when(end, |d| d.rounded_r(px(RADIUS_CARD)))
                    .when(!end, |d| d.border_r_1().border_color(th.line))
            };
            if !spine || hosts_edit {
                face = face.child(
                    div()
                        .w(px(g.pane))
                        .h_full()
                        .flex()
                        .flex_col()
                        .when(!spine, |d| d.opacity(clear))
                        .child(self.pane_header(i, &th, cx))
                        .child(div().flex_1().min_h_0().child(view)),
                );
            }
            if spine {
                face = face.child(self.spine(i, shown, &th, window, cx));
            } else if clear < 1. {
                face = face.child(
                    self.spine_title(i, &th, window, cx)
                        .absolute()
                        .top_0()
                        .left_0()
                        .opacity(1. - clear),
                );
            }
            if separate {
                face = face.child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded_l(px(RADIUS_CARD))
                        .when(ends, |d| d.rounded_r(px(RADIUS_CARD)))
                        .border_1()
                        .border_color(th.frame.line),
                );
            }
            if self.key_focus && self.focused == i {
                face = face.child(
                    div()
                        .debug_selector(move || format!("stack-focus-{i}"))
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left_0()
                        .w(px(shown))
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
                    .when(separate, |d| {
                        let before = i.checked_sub(1);
                        let float = Float {
                            below: before.map(|b| left - g.left(b, s)),
                            over: before.map_or(0., |b| g.pane - g.visible(b, s)),
                            hidden: 1. - shown / g.pane,
                            ends,
                        };
                        d.child(
                            div()
                                .absolute()
                                .top_0()
                                .left_0()
                                .bottom(px(CARD_GAP))
                                .w(px(width))
                                .child(float_shadow(float, &th)),
                        )
                    })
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

    fn spine_title(&self, i: usize, th: &Theme, window: &Window, cx: &Context<Self>) -> Div {
        let room = f32::from(window.viewport_size().height)
            - TOP_BAR_MIN_HEIGHT
            - CARD_GAP
            - 2. * SPINE_TITLE_TOP;
        div()
            .w(px(PANE_SPINE))
            .pt(px(SPINE_TITLE_TOP))
            .flex()
            .justify_center()
            .child(turned(&self.entry_title(i, cx), room, th.ink_2, window, cx))
    }

    fn spine(
        &self,
        i: usize,
        w: f32,
        th: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let title = self.entry_title(i, cx);
        let name = self.spine_title(i, th, window, cx);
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
            .bg(th.paper)
            .cursor_pointer()
            .hover(|d| d.bg(th.hover))
            .child(name)
            .tooltip(move |_, cx| cx.new(|_| Tip::new(title.clone())).into())
            .on_click(cx.listener(move |this, _, window, cx| this.open_spine(i, window, cx)))
            .into_any_element()
    }
}
