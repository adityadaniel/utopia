use std::time::{Duration, Instant};

use gpui::{
    canvas, div, hsla, point, prelude::*, px, AnyElement, App, BorrowAppContext, BoxShadow,
    ContentMask, Corners, Div, ElementId, FontWeight, Global, ScrollWheelEvent, Window,
};
use utopia_ui::pane_stack::Geometry;
use utopia_ui::theme::Theme;

use crate::look::{Look, Page};
use crate::preview::{card_shadow, pane};

const SLIDE: Duration = Duration::from_millis(320);
const TITLE_FADE: f32 = 60.;
const LIFT_AFTER: f32 = 90.;

#[derive(Default)]
pub struct Deck {
    scroll: f32,
    slide: Option<(f32, f32, Instant)>,
    count: usize,
}

impl Global for Deck {}

impl Deck {
    pub fn jump(scroll: f32, count: usize) -> Self {
        Self {
            scroll,
            slide: None,
            count,
        }
    }

    fn step(&mut self, g: &Geometry) -> bool {
        if self.count != g.count {
            if self.count != 0 {
                self.slide_to(g.reveal(g.count - 1, self.scroll));
            }
            self.count = g.count;
        }
        if let Some((from, to, start)) = self.slide {
            let t = (start.elapsed().as_secs_f32() / SLIDE.as_secs_f32()).min(1.);
            self.scroll = from + (to - from) * (1. - (1. - t).powi(3));
            if t >= 1. {
                self.slide = None;
            }
        }
        self.scroll = self.scroll.clamp(0., g.max_scroll());
        self.slide.is_some()
    }

    fn slide_to(&mut self, to: f32) {
        self.slide = Some((self.scroll, to, Instant::now()));
    }
}

pub fn geometry(look: Look, room: f32, count: usize) -> Geometry {
    let gap = look.pane_gap as f32;
    Geometry::fit(
        look.pane_width as f32 + gap,
        look.strip as f32,
        look.strip as f32 + TITLE_FADE,
        room + gap,
        count,
    )
}

fn covered(g: &Geometry, i: usize, s: f32, gap: f32) -> f32 {
    if i + 1 >= g.count {
        return 0.;
    }
    (g.left(i, s) + g.pane - gap - g.left(i + 1, s)).max(0.)
}

fn cast(look: Look, over: f32) -> Vec<BoxShadow> {
    let lift = (over / LIFT_AFTER).min(1.) * look.lift as f32 / 100.;
    let layer = |alpha: f32, x: f32, y: f32, blur: f32| BoxShadow {
        color: hsla(0., 0., 0., alpha * if look.dark { 1.8 } else { 1. }),
        offset: point(px(x), px(y)),
        blur_radius: px(blur),
        spread_radius: px(0.),
    };
    vec![
        layer(0.22 * lift, -1., 0., 5.),
        layer(0.34 * lift, -6., 4., look.lift_size as f32),
    ]
}

fn shadow(look: Look, over: f32, below: f32, lower: f32, hidden: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let corners = Corners::all(px(look.radius as f32));
            let reach = px(look.lift_size as f32 * 2. + 16.);
            window.paint_layer(bounds.dilate(reach), |window| {
                let mut rest = card_shadow();
                for layer in &mut rest {
                    layer.color.a *= 1. - 0.85 * hidden;
                }
                window.paint_shadows(bounds, corners, &rest);
                if over <= 0. {
                    return;
                }
                let mut card = bounds;
                card.origin.x -= px(below);
                card.origin.y += px(lower);
                card.size.width = px(below + over);
                card.size.height -= px(lower * 2.);
                window.with_content_mask(Some(ContentMask { bounds: card }), |window| {
                    window.paint_shadows(bounds, corners, &cast(look, over));
                });
            });
        },
    )
    .absolute()
    .size_full()
}

fn edge_title(which: Page, look: Look, th: &Theme) -> Div {
    div()
        .absolute()
        .top(px(18.))
        .left_0()
        .w(px(look.strip as f32))
        .flex()
        .flex_col()
        .items_center()
        .text_size(px(12.))
        .line_height(px(14.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(th.ink_2)
        .children(
            which
                .title()
                .chars()
                .map(|c| div().h(px(14.)).child(c.to_string())),
        )
}

pub fn deck(
    look: Look,
    open: &[Page],
    room: f32,
    th: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let g = geometry(look, room, open.len());
    let gap = look.pane_gap as f32;
    let (s, moving) = cx.update_global::<Deck, _>(|deck, _| {
        let moving = deck.step(&g);
        (deck.scroll, moving)
    });
    if moving {
        window.request_animation_frame();
    }
    let hidden: Vec<f32> = (0..g.count).map(|i| covered(&g, i, s, gap)).collect();
    let full = (g.pane - gap - g.spine).max(1.);
    let depths = hidden.clone();
    let step_back = move |i: usize| {
        let depth: f32 = depths[i..].iter().map(|h| (h / full).min(1.)).sum();
        (depth * look.step as f32).min(48.)
    };
    let wheel = move |e: &ScrollWheelEvent, window: &mut Window, cx: &mut App| {
        let by = e.delta.pixel_delta(px(20.));
        if by.x.abs() <= by.y.abs() {
            return;
        }
        cx.update_global::<Deck, _>(|deck, _| {
            deck.slide = None;
            deck.scroll = (deck.scroll - f32::from(by.x)).clamp(0., g.max_scroll());
        });
        window.refresh();
    };
    div()
        .id("deck")
        .relative()
        .flex_1()
        .min_h_0()
        .on_scroll_wheel(wheel)
        .children(open.iter().enumerate().filter_map(|(i, which)| {
            let left = g.left(i, s);
            if left > room + look.inset as f32 {
                return None;
            }
            let over = if i == 0 { 0. } else { hidden[i - 1] };
            let back = step_back(i);
            let (below, lower) = if i == 0 {
                (0., 0.)
            } else {
                (left - g.left(i - 1, s), step_back(i - 1) - back)
            };
            let seen = g.pane - gap - hidden[i];
            let folded = (1. - (seen - g.spine) / TITLE_FADE).clamp(0., 1.);
            let shade = (hidden[i] / full).min(1.) * look.shade as f32 / 100.;
            let target = g.spine_target(i);
            Some(
                div()
                    .id(ElementId::from(("card", i)))
                    .absolute()
                    .top(px(back))
                    .bottom(px(back))
                    .left(px(left))
                    .w(px(g.pane - gap))
                    .occlude()
                    .on_scroll_wheel(wheel)
                    .child(shadow(look, over, below, lower, (hidden[i] / full).min(1.)))
                    .child(
                        div()
                            .size_full()
                            .relative()
                            .flex()
                            .bg(th.paper)
                            .rounded(px(look.radius as f32))
                            .border_1()
                            .border_color(th.ink.opacity(if look.dark { 0.11 } else { 0.05 }))
                            .when(folded < 1., |d| {
                                d.child(
                                    div()
                                        .size_full()
                                        .flex()
                                        .opacity(1. - folded)
                                        .child(pane(*which, i, open, look, th)),
                                )
                            })
                            .when(folded > 0., |d| {
                                d.child(edge_title(*which, look, th).opacity(folded))
                            })
                            .when(shade > 0., |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .inset_0()
                                        .rounded(px(look.radius as f32))
                                        .bg(hsla(0., 0., 0., shade)),
                                )
                            }),
                    )
                    .when(folded > 0.5, |d| {
                        d.cursor_pointer().on_click(move |_, window, cx| {
                            cx.update_global::<Deck, _>(|deck, _| deck.slide_to(target));
                            window.refresh();
                        })
                    }),
            )
        }))
        .into_any_element()
}
