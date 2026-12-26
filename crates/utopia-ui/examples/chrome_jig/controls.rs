use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    canvas, div, prelude::*, px, relative, Bounds, ClipboardItem, Context, Div, FontWeight,
    MouseButton, Pixels, Render, SharedString, Stateful, Window,
};
use utopia_ui::appearance::{Density, Indent};
use utopia_ui::theme::{outline_button, theme, Theme};

use crate::look::{change, Backdrop, Icons, Layout, Look, Page, Split, Tint, Wallpaper, PRESETS};
use crate::native;

pub struct Controls;

fn section(label: &'static str, th: &Theme) -> Div {
    div().flex().flex_col().gap(px(6.)).child(
        div()
            .text_size(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(th.ink_3)
            .child(label),
    )
}

fn choice(id: String, label: &'static str, on: bool, th: &Theme) -> Stateful<Div> {
    div()
        .id(SharedString::from(id))
        .h(px(28.))
        .px(px(10.))
        .flex()
        .items_center()
        .rounded(px(6.))
        .border_1()
        .border_color(if on { th.link } else { th.line_strong })
        .text_size(px(13.))
        .text_color(if on { th.link } else { th.ink })
        .when(on, |d| d.bg(th.link_tint))
        .hover(|d| d.bg(th.hover))
        .cursor_pointer()
        .child(label)
}

fn pick<T: Copy + PartialEq + 'static>(
    label: &'static str,
    options: Vec<(&'static str, T)>,
    now: T,
    set: fn(&mut Look, T),
    th: &Theme,
) -> Div {
    section(label, th).child(div().flex().flex_wrap().gap(px(6.)).children(
        options.into_iter().map(|(name, value)| {
            choice(format!("{label}-{name}"), name, now == value, th)
                .on_click(move |_, _, cx| change(cx, |l| set(l, value)))
        }),
    ))
}

type Field = fn(&mut Look) -> &mut i32;

fn slide(
    label: &'static str,
    range: (i32, i32),
    by: i32,
    field: Field,
    look: Look,
    th: &Theme,
) -> Div {
    let (mut now, mut base) = (look, look.base());
    let (value, original) = (*field(&mut now), *field(&mut base));
    let (min, max) = range;
    let part = (value - min) as f32 / (max - min) as f32;
    let track: Rc<Cell<Bounds<Pixels>>> = Rc::default();
    let set = {
        let track = track.clone();
        move |x: Pixels, cx: &mut gpui::App| {
            let area = track.get();
            if area.size.width <= px(0.) {
                return;
            }
            let part = ((x - area.left()) / area.size.width).clamp(0., 1.);
            let raw = min as f32 + part * (max - min) as f32;
            let next = ((raw / by as f32).round() as i32 * by).clamp(min, max);
            change(cx, |l| *field(l) = next);
        }
    };
    let press = set.clone();
    let changed = value != original;
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .h(px(22.))
                .flex()
                .items_center()
                .gap(px(8.))
                .text_size(px(13.))
                .text_color(th.ink)
                .child(
                    div()
                        .flex_1()
                        .when(changed, |d| d.font_weight(FontWeight::SEMIBOLD))
                        .child(label),
                )
                .child(value.to_string())
                .when(changed, |d| {
                    d.child(
                        div()
                            .id(SharedString::from(format!("reset-{label}")))
                            .text_color(th.link)
                            .cursor_pointer()
                            .on_click(move |_, _, cx| change(cx, |l| *field(l) = original))
                            .child(format!("reset to {original}")),
                    )
                }),
        )
        .child(
            div()
                .id(SharedString::from(format!("slide-{label}")))
                .h(px(20.))
                .flex()
                .items_center()
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, move |e, _, cx| press(e.position.x, cx))
                .on_mouse_move(move |e, _, cx| {
                    if e.pressed_button == Some(MouseButton::Left) {
                        set(e.position.x, cx);
                    }
                })
                .child(
                    div()
                        .relative()
                        .w_full()
                        .h(px(4.))
                        .rounded_full()
                        .bg(th.line_strong)
                        .child(
                            canvas(move |area, _, _| track.set(area), |_, _, _, _| {})
                                .absolute()
                                .size_full(),
                        )
                        .child(div().h_full().w(relative(part)).rounded_full().bg(th.link))
                        .child(
                            div()
                                .absolute()
                                .top(px(-5.))
                                .left(relative(part))
                                .ml(px(-7.))
                                .size(px(14.))
                                .rounded_full()
                                .border_1()
                                .border_color(th.link)
                                .bg(th.paper),
                        ),
                ),
        )
}

const STACK_SLIDES: [(&str, (i32, i32), i32, Field); 6] = [
    ("Shadow on the card below %", (0, 100), 5, |l| &mut l.lift),
    ("Shadow size", (8, 60), 2, |l| &mut l.lift_size),
    ("Covered card gets darker %", (0, 20), 1, |l| &mut l.shade),
    ("Covered card steps back", (0, 12), 1, |l| &mut l.step),
    ("Edge that stays visible", (16, 72), 2, |l| &mut l.strip),
    ("Card width", (420, 760), 10, |l| &mut l.pane_width),
];

fn heading(label: &'static str, th: &Theme) -> Div {
    div()
        .pt(px(12.))
        .border_t_1()
        .border_color(th.line)
        .text_size(px(15.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(th.ink)
        .child(label)
}

fn yes_no() -> Vec<(&'static str, bool)> {
    vec![("On", true), ("Off", false)]
}

impl Render for Controls {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let th = &theme(cx).clone();
        let look = *cx.global::<Look>();
        let mut backdrops = vec![
            ("Opaque", Backdrop::Opaque),
            ("GPUI blur", Backdrop::GpuiBlur),
            ("Sidebar", Backdrop::Sidebar),
            ("Under window", Backdrop::UnderWindow),
            ("Header", Backdrop::Header),
            ("Menu", Backdrop::Menu),
            ("HUD", Backdrop::Hud),
        ];
        if native::has_glass() {
            backdrops.push(("Liquid Glass", Backdrop::Glass));
        }
        let changed = look.changes().len();
        let stacked = look.panes > 1;
        let card = look.layout == Layout::Card;
        div()
            .id("controls")
            .size_full()
            .overflow_y_scroll()
            .bg(th.paper)
            .font_family(".SystemUIFont")
            .p(px(16.))
            .pt(px(44.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(outline_button("copy", "Copy these values", th).on_click(
                        move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(look.summary()));
                        },
                    ))
                    .child(
                        outline_button("reset", "Reset", th)
                            .on_click(|_, _, cx| change(cx, |l| *l = l.base())),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(th.ink_3)
                            .child(format!("{changed} changed")),
                    ),
            )
            .child(
                section("Preset", th).child(div().flex().gap(px(6.)).children(
                    PRESETS.iter().enumerate().map(|(i, (name, preset))| {
                        choice(format!("preset-{name}"), name, look.preset == i, th)
                            .on_click(move |_, _, cx| change(cx, |l| *l = l.with_preset(*preset)))
                    }),
                )),
            )
            .child(pick(
                "Appearance",
                vec![("Light", false), ("Dark", true)],
                look.dark,
                |l, v| l.dark = v,
                th,
            ))
            .child(heading("Icons", th))
            .child(pick(
                "Sidebar icons",
                vec![
                    ("Off", Icons::Off),
                    ("Gray", Icons::Gray),
                    ("Color", Icons::Color),
                ],
                look.icons,
                |l, v| l.icons = v,
                th,
            ))
            .child(pick(
                "Icon next to the page title",
                yes_no(),
                look.title_icon,
                |l, v| l.title_icon = v,
                th,
            ))
            .child(heading("Panes", th))
            .child(pick(
                "Open pages",
                vec![
                    ("Single", 1),
                    ("2", 2),
                    ("3", 3),
                    ("4", 4),
                    ("5", 5),
                    ("6", 6),
                ],
                look.panes,
                |l, v| l.panes = v,
                th,
            ))
            .when(!stacked, |d| {
                d.child(pick(
                    "Page",
                    Page::STACK.map(|p| (p.title(), p)).to_vec(),
                    look.page,
                    |l, v| l.page = v,
                    th,
                ))
            })
            .when(stacked && card, |d| {
                d.child(pick(
                    "Panes look like",
                    vec![
                        ("Stacked cards", Split::Stack),
                        ("Cut cards", Split::Cards),
                        ("One card", Split::Joined),
                    ],
                    look.split,
                    |l, v| l.split = v,
                    th,
                ))
            })
            .when(look.stack(), |d| {
                d.children(
                    STACK_SLIDES
                        .map(|(label, range, by, field)| slide(label, range, by, field, look, th)),
                )
            })
            .when(stacked && (look.cards() || look.stack()), |d| {
                d.child(slide(
                    "Space between panes",
                    (0, 24),
                    1,
                    |l| &mut l.pane_gap,
                    look,
                    th,
                ))
            })
            .when(stacked && !look.stack(), |d| {
                d.child(slide(
                    "Narrowest pane",
                    (320, 560),
                    10,
                    |l| &mut l.pane_min,
                    look,
                    th,
                ))
            })
            .child(heading("Window", th))
            .child(pick(
                "Layout",
                vec![("Flat", Layout::Flat), ("Card", Layout::Card)],
                look.layout,
                |l, v| l.layout = v,
                th,
            ))
            .child(pick(
                "Window material",
                backdrops,
                look.backdrop,
                |l, v| l.backdrop = v,
                th,
            ))
            .child(pick(
                "Chrome color",
                vec![
                    ("Paper", Tint::Paper),
                    ("Gray", Tint::Gray),
                    ("Blue", Tint::Blue),
                    ("Green", Tint::Green),
                    ("Rose", Tint::Rose),
                ],
                look.tint,
                |l, v| l.tint = v,
                th,
            ))
            .when(look.backdrop != Backdrop::Opaque, |d| {
                d.child(slide(
                    "Color strength %",
                    (0, 100),
                    5,
                    |l| &mut l.strength,
                    look,
                    th,
                ))
            })
            .when(card, |d| {
                d.child(slide("Card inset", (0, 24), 1, |l| &mut l.inset, look, th))
                    .child(slide(
                        "Card corner",
                        (0, 28),
                        1,
                        |l| &mut l.radius,
                        look,
                        th,
                    ))
                    .child(pick(
                        "Card shadow",
                        yes_no(),
                        look.shadow,
                        |l, v| l.shadow = v,
                        th,
                    ))
            })
            .child(heading("Sidebar", th))
            .child(pick(
                "Calendar",
                yes_no(),
                look.calendar,
                |l, v| l.calendar = v,
                th,
            ))
            .child(slide(
                "Sidebar width",
                (200, 340),
                4,
                |l| &mut l.sidebar_width,
                look,
                th,
            ))
            .child(slide(
                "Row height",
                (24, 44),
                1,
                |l| &mut l.row_height,
                look,
                th,
            ))
            .child(slide(
                "Row corner",
                (0, 16),
                1,
                |l| &mut l.row_radius,
                look,
                th,
            ))
            .child(heading("Page", th))
            .child(slide(
                "Text size",
                (13, 20),
                1,
                |l| &mut l.text_size,
                look,
                th,
            ))
            .child(slide(
                "Title size",
                (22, 44),
                1,
                |l| &mut l.title_size,
                look,
                th,
            ))
            .child(slide(
                "Page width",
                (520, 1000),
                10,
                |l| &mut l.page_width,
                look,
                th,
            ))
            .child(pick(
                "Density",
                vec![
                    ("Tight", Density::Tight),
                    ("Normal", Density::Normal),
                    ("Relaxed", Density::Relaxed),
                ],
                look.density,
                |l, v| l.density = v,
                th,
            ))
            .child(pick(
                "Indent",
                vec![("Wide", Indent::Wide), ("Narrow", Indent::Narrow)],
                look.indent,
                |l, v| l.indent = v,
                th,
            ))
            .child(pick(
                "Show hover and editing",
                yes_no(),
                look.states,
                |l, v| l.states = v,
                th,
            ))
            .child(heading("Test", th))
            .child(pick(
                "Go gray when not in front",
                yes_no(),
                look.follows_focus,
                |l, v| l.follows_focus = v,
                th,
            ))
            .child(pick(
                "Dark popover",
                yes_no(),
                look.popover,
                |l, v| l.popover = v,
                th,
            ))
            .child(pick(
                "Test wallpaper",
                vec![
                    ("Off", Wallpaper::Off),
                    ("Blue", Wallpaper::Blue),
                    ("Dark", Wallpaper::Dark),
                    ("Stripes", Wallpaper::Stripes),
                ],
                look.wallpaper,
                |l, v| l.wallpaper = v,
                th,
            ))
    }
}
