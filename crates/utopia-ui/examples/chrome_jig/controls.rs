use gpui::{
    div, prelude::*, px, ClipboardItem, Context, Div, FontWeight, Render, SharedString, Stateful,
    Window,
};
use utopia_ui::theme::{outline_button, theme, Theme};

use crate::look::{change, Backdrop, Layout, Look, Tint, Wallpaper, PRESETS};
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

fn step(
    label: &'static str,
    value: i32,
    unit: &'static str,
    by: i32,
    max: i32,
    field: fn(&mut Look) -> &mut i32,
    th: &Theme,
) -> Div {
    let button = |sign: &'static str, delta: i32| {
        choice(format!("{label}{sign}"), sign, false, th).on_click(move |_, _, cx| {
            change(cx, |l| {
                let v = field(l);
                *v = (*v + delta).clamp(0, max);
            })
        })
    };
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .flex_1()
                .text_size(px(13.))
                .text_color(th.ink)
                .child(label),
        )
        .child(button("−", -by))
        .child(
            div()
                .w(px(48.))
                .text_center()
                .text_size(px(13.))
                .text_color(th.ink)
                .child(format!("{value}{unit}")),
        )
        .child(button("+", by))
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
            .gap(px(16.))
            .child(
                section("Preset", th).child(div().flex().gap(px(6.)).children(PRESETS.iter().map(
                    |(name, preset)| {
                        choice(format!("preset-{name}"), name, look.is_preset(*preset), th)
                            .on_click(move |_, _, cx| change(cx, |l| *l = l.with_preset(*preset)))
                    },
                ))),
            )
            .child(pick(
                "Appearance",
                vec![("Light", false), ("Dark", true)],
                look.dark,
                |l, v| l.dark = v,
                th,
            ))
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
            .child(step(
                "Color strength",
                look.strength,
                "%",
                5,
                100,
                |l| &mut l.strength,
                th,
            ))
            .child(step(
                "Card inset",
                look.inset,
                "",
                2,
                24,
                |l| &mut l.inset,
                th,
            ))
            .child(step(
                "Card corner",
                look.radius,
                "",
                2,
                28,
                |l| &mut l.radius,
                th,
            ))
            .child(pick(
                "Card shadow",
                yes_no(),
                look.shadow,
                |l, v| l.shadow = v,
                th,
            ))
            .child(pick(
                "Colored icons",
                yes_no(),
                look.color_icons,
                |l, v| l.color_icons = v,
                th,
            ))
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
            .child(
                outline_button("copy", "Copy these values", th).on_click(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(format!("{look:#?}")));
                }),
            )
    }
}
