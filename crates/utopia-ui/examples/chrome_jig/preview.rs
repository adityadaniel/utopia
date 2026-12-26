use gpui::{
    div, hsla, linear_color_stop, linear_gradient, point, prelude::*, px, rgb, App, BoxShadow,
    Context, Div, FontWeight, Hsla, Render, Window,
};
use utopia_ui::icons::{icon, Icon};
use utopia_ui::theme::{theme, Theme, BODY, PAGE_TITLE, SECTION, SMALL, UI};

use crate::look::{Backdrop, Layout, Look, Wallpaper};
use crate::native::{self, Native};

const SIDEBAR: f32 = 248.;

fn hue(light: u32, dark: u32, look: Look) -> Hsla {
    rgb(if look.dark { dark } else { light }).into()
}

fn push_native(window: &mut Window, cx: &mut App, native: Native) {
    window.set_background_appearance(native.backdrop.gpui());
    if let Some(view) = native::view_of(window) {
        cx.spawn(async move |_| native::apply(view, native))
            .detach();
    }
}

pub struct Preview {
    applied: Option<Native>,
}

impl Preview {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self { applied: None };
        this.sync(window, cx);
        cx.observe_global_in::<Look>(window, |this, window, cx| {
            this.sync(window, cx);
            cx.notify();
        })
        .detach();
        this
    }

    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let look = *cx.global::<Look>();
        let native = Native {
            backdrop: look.backdrop,
            dark: look.dark,
            follows_focus: look.follows_focus,
        };
        if self.applied != Some(native) {
            self.applied = Some(native);
            push_native(window, cx, native);
        }
    }
}

fn row(
    glyph: Icon,
    color: Hsla,
    label: &'static str,
    active: bool,
    count: &'static str,
    th: &Theme,
) -> Div {
    div()
        .h(px(30.))
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(7.))
        .when(active, |d| d.bg(th.ink.opacity(0.065)))
        .child(icon(glyph, 16., color))
        .child(
            div()
                .flex_1()
                .text_size(px(UI.size))
                .text_color(th.ink)
                .when(active, |d| d.font_weight(FontWeight::MEDIUM))
                .child(label),
        )
        .child(div().text_size(px(12.)).text_color(th.ink_3).child(count))
}

fn group(label: &'static str, th: &Theme) -> Div {
    div()
        .pt(px(16.))
        .pb(px(4.))
        .px(px(8.))
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(th.ink_3)
        .child(label)
}

fn sidebar(look: Look, th: &Theme) -> Div {
    let tone = |light, dark| {
        if look.color_icons {
            hue(light, dark, look)
        } else {
            th.ink_3
        }
    };
    let blue = tone(0x1B7FE8, 0x5AA9F8);
    let green = tone(0x23915A, 0x55C48A);
    let amber = tone(0xD98A00, 0xF2B63C);
    let rose = tone(0xD63C5E, 0xF27A95);
    let violet = tone(0x7A55D6, 0xA98BF2);
    let teal = tone(0x0E8C99, 0x4CC3CF);
    div()
        .w(px(SIDEBAR))
        .h_full()
        .flex_none()
        .flex()
        .flex_col()
        .px(px(10.))
        .child(div().h(px(52.)).flex_none())
        .child(row(Icon::Search, th.ink_3, "Search", false, "⌘K", th))
        .child(row(Icon::Calendar, rose, "Daily Notes", false, "", th))
        .child(row(Icon::SquareCheck, blue, "Tasks", false, "11", th))
        .child(group("Pinned", th))
        .child(row(Icon::Book, violet, "Reading", true, "2", th))
        .child(row(Icon::Globe, teal, "Kyoto trip", false, "5", th))
        .child(row(Icon::Flag, amber, "Atlas Launch", false, "6", th))
        .child(group("Recent", th))
        .child(row(Icon::Page, green, "Dashboard", false, "", th))
        .child(row(Icon::Users, blue, "Beta Kickoff", false, "", th))
        .child(row(Icon::Person, rose, "Ana Lovelace", false, "7", th))
        .child(row(Icon::Page, th.ink_3, "Import plan", false, "", th))
        .child(div().flex_1())
        .child(
            div()
                .h(px(44.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(icon(Icon::Plus, 16., th.ink_3))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(13.))
                        .text_color(th.ink_2)
                        .child("New page"),
                )
                .child(icon(Icon::Settings, 16., th.ink_3)),
        )
}

fn tab(label: &'static str, active: bool, look: Look, th: &Theme) -> Div {
    div()
        .h(px(28.))
        .px(px(12.))
        .flex()
        .items_center()
        .rounded(px(8.))
        .text_size(px(13.))
        .text_color(if active { th.ink } else { th.ink_3 })
        .when(active, |d| {
            d.font_weight(FontWeight::MEDIUM)
                .bg(if look.layout == Layout::Card {
                    th.paper
                } else {
                    th.hover
                })
        })
        .child(label)
}

fn top_bar(look: Look, th: &Theme) -> Div {
    div()
        .h(px(52.))
        .flex_none()
        .px(px(16.))
        .flex()
        .items_center()
        .gap(px(6.))
        .child(icon(Icon::ArrowLeft, 16., th.ink_3))
        .child(div().w(px(8.)))
        .child(tab("Reading", true, look, th))
        .child(tab("Atlas Launch", false, look, th))
        .child(icon(Icon::Plus, 14., th.ink_3))
        .child(div().flex_1())
        .child(icon(Icon::Pin, 16., th.ink_3))
        .child(div().w(px(8.)))
        .child(icon(Icon::SidebarRight, 16., th.ink_3))
}

fn block(text: &'static str, depth: f32, th: &Theme) -> Div {
    div()
        .pl(px(depth * 26.))
        .flex()
        .items_center()
        .gap(px(12.))
        .child(div().size(px(5.)).rounded_full().bg(th.bullet))
        .child(
            div()
                .text_size(px(BODY.size))
                .line_height(px(BODY.line))
                .text_color(th.ink)
                .child(text),
        )
}

fn reference(day: &'static str, text: &'static str, th: &Theme) -> Div {
    div()
        .py(px(10.))
        .px(px(16.))
        .child(
            div()
                .text_size(px(SMALL.size))
                .text_color(th.link)
                .child(day),
        )
        .child(
            div()
                .text_size(px(14.))
                .line_height(px(24.))
                .text_color(th.ink_2)
                .child(text),
        )
}

fn page(look: Look, th: &Theme) -> Div {
    let accent = if look.color_icons {
        hue(0x7A55D6, 0xA98BF2, look)
    } else {
        th.ink_3
    };
    div()
        .flex_1()
        .min_h_0()
        .overflow_hidden()
        .flex()
        .justify_center()
        .child(
            div()
                .w_full()
                .max_w(px(680.))
                .px(px(36.))
                .pt(px(40.))
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .child(icon(Icon::Book, 28., accent))
                        .child(PAGE_TITLE.apply(div()).text_color(th.ink).child("Reading")),
                )
                .child(
                    div()
                        .pt(px(8.))
                        .pb(px(20.))
                        .text_size(px(14.))
                        .text_color(th.muted)
                        .child("First mentioned December 26th, 2026"),
                )
                .child(block("A list of what is worth finishing", 0., th))
                .child(block("On conflict-free replicated data types", 0., th))
                .child(block(
                    "The merge is the interesting part, not the transport",
                    1.,
                    th,
                ))
                .child(block("Ana Lovelace keeps the migration notes", 0., th))
                .child(
                    SECTION
                        .apply(div())
                        .pt(px(28.))
                        .pb(px(8.))
                        .text_color(th.ink)
                        .child("Linked references"),
                )
                .child(
                    div()
                        .rounded(px(10.))
                        .bg(th.well)
                        .child(reference(
                            "December 26th, 2026",
                            "Reading: finished the chapter on CRDTs",
                            th,
                        ))
                        .child(reference(
                            "December 22nd, 2026",
                            "Reading: two chapters on merge semantics",
                            th,
                        )),
                ),
        )
}

fn card_shadow() -> Vec<BoxShadow> {
    vec![
        BoxShadow {
            color: hsla(0., 0., 0., 0.10),
            offset: point(px(0.), px(1.)),
            blur_radius: px(3.),
            spread_radius: px(0.),
        },
        BoxShadow {
            color: hsla(0., 0., 0., 0.07),
            offset: point(px(0.), px(4.)),
            blur_radius: px(16.),
            spread_radius: px(0.),
        },
    ]
}

impl Render for Preview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let th = theme(cx);
        let look = *cx.global::<Look>();
        let chrome = look.chrome(th);
        let base = div().size_full().flex().font_family(".SystemUIFont");
        match look.layout {
            Layout::Flat => base
                .child(
                    sidebar(look, th)
                        .bg(chrome)
                        .border_r_1()
                        .border_color(th.ink.opacity(0.07)),
                )
                .child(
                    div()
                        .flex_1()
                        .h_full()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .bg(th.paper)
                        .child(top_bar(look, th))
                        .child(page(look, th)),
                ),
            Layout::Card => base.bg(chrome).child(sidebar(look, th)).child(
                div()
                    .flex_1()
                    .h_full()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .pr(px(look.inset as f32))
                    .pb(px(look.inset as f32))
                    .child(top_bar(look, th))
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .rounded(px(look.radius as f32))
                            .bg(th.paper)
                            .when(look.shadow, |d| d.shadow(card_shadow()))
                            .child(page(look, th)),
                    ),
            ),
        }
    }
}

pub struct Popover;

impl Popover {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        push_native(
            window,
            cx,
            Native {
                backdrop: Backdrop::Hud,
                dark: true,
                follows_focus: false,
            },
        );
        Self
    }
}

impl Render for Popover {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let th = Theme::dark();
        let item = |glyph, color: u32, label, on: bool| {
            row(
                glyph,
                if on { th.ink } else { rgb(color).into() },
                label,
                false,
                "",
                &th,
            )
            .when(on, |d| d.bg(rgb(0x2F62D9)))
        };
        div()
            .size_full()
            .p(px(8.))
            .font_family(".SystemUIFont")
            .bg(th.shelf.opacity(0.72))
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                div()
                    .h(px(30.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.))
                    .text_color(th.ink_2)
                    .child("Go to a day"),
            )
            .child(item(Icon::Star, 0xF2B63C, "Today", true))
            .child(item(Icon::Clock, 0xA98BF2, "Tomorrow", false))
            .child(item(Icon::Calendar, 0xF27A95, "Next Monday", false))
            .child(item(Icon::Flag, 0x55C48A, "January 27th, 2027", false))
    }
}

pub struct WallpaperView;

impl Render for WallpaperView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = *cx.global::<Look>();
        let fill = |angle: f32, a: u32, b: u32| {
            linear_gradient(
                angle,
                linear_color_stop(rgb(a), 0.),
                linear_color_stop(rgb(b), 1.),
            )
        };
        let base = div().size_full().flex().flex_col();
        match look.wallpaper {
            Wallpaper::Dark => base
                .child(div().flex_1().bg(fill(120., 0x0B1026, 0x3A1C5C)))
                .child(div().flex_1().bg(fill(60., 0x3A1C5C, 0x0B1026))),
            Wallpaper::Stripes => base.children((0..12).map(|i| {
                div().flex_1().bg(if i % 2 == 0 {
                    rgb(0xFFFFFF)
                } else {
                    rgb(0x111111)
                })
            })),
            _ => base
                .child(div().h(px(260.)).bg(fill(180., 0x9DB6DD, 0xE7DCCB)))
                .child(div().h(px(150.)).bg(fill(100., 0x0B49D8, 0x3FB8F0)))
                .child(div().h(px(180.)).bg(fill(80., 0x18A5E0, 0xBFE6F7)))
                .child(div().flex_1().bg(fill(110., 0x0A37B8, 0x6EA6D8))),
        }
    }
}
