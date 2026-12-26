use gpui::{
    div, hsla, linear_color_stop, linear_gradient, point, prelude::*, px, rgb, AnyElement, App,
    BoxShadow, Context, Div, ElementId, FontWeight, Hsla, Render, Stateful, Window,
};
use utopia_ui::icons::{icon, Icon};
use utopia_ui::theme::{theme, Theme, UI};

use crate::blocks::Paper;
use crate::deck::deck;
use crate::look::{change, Backdrop, Icons, Layout, Look, Page, Wallpaper};
use crate::native::{self, Native};
use crate::pages::{hue, page};

const SPINE: f32 = 40.;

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
    glyph: Option<(Icon, Hsla)>,
    label: &'static str,
    active: bool,
    count: &'static str,
    look: Look,
    th: &Theme,
) -> Stateful<Div> {
    div()
        .id(label)
        .h(px(look.row_height as f32))
        .flex_none()
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(look.row_radius as f32))
        .when(active, |d| d.bg(th.ink.opacity(0.07)))
        .when(!active, |d| d.hover(|d| d.bg(th.ink.opacity(0.04))))
        .children(glyph.map(|(glyph, color)| icon(glyph, 16., color)))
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
        .flex_none()
        .pt(px(16.))
        .pb(px(4.))
        .px(px(8.))
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(th.ink_3)
        .child(label)
}

fn calendar(th: &Theme) -> Div {
    let cell = |text: String| {
        div()
            .flex_1()
            .h(px(28.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .text_size(px(12.))
            .line_height(px(16.))
            .child(text)
    };
    div()
        .flex_none()
        .pt(px(16.))
        .child(
            div()
                .px(px(8.))
                .pb(px(4.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(th.ink)
                        .child("December 2026"),
                )
                .child(icon(Icon::ChevronLeft, 14., th.ink_3))
                .child(icon(Icon::ChevronRight, 14., th.ink_3)),
        )
        .child(
            div().flex().text_color(th.ink_3).children(
                ["S", "M", "T", "W", "T", "F", "S"]
                    .iter()
                    .map(|d| cell(d.to_string())),
            ),
        )
        .children((0..5).map(|week| {
            div().flex().children((0..7).map(|day| {
                let n = week * 7 + day - 1;
                let (label, inside) = match n {
                    ..=0 => (n + 30, false),
                    32.. => (n - 31, false),
                    _ => (n, true),
                };
                let today = inside && n == 26;
                let noted = inside && [1, 9, 15, 22, 23, 26].contains(&n);
                cell(label.to_string())
                    .rounded(px(6.))
                    .text_color(if today {
                        th.paper
                    } else if inside {
                        th.ink
                    } else {
                        th.ink_3
                    })
                    .when(today, |d| d.bg(th.link).font_weight(FontWeight::MEDIUM))
                    .when(noted, |d| {
                        d.child(div().size(px(3.)).rounded_full().bg(if today {
                            th.paper
                        } else {
                            th.link
                        }))
                    })
            }))
        }))
}

fn go(page: Page) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) {
    move |_, _, cx| change(cx, |l| l.page = page)
}

fn sidebar(look: Look, th: &Theme) -> Div {
    let glyph = |glyph, light, dark| match look.icons {
        Icons::Off => None,
        Icons::Gray => Some((glyph, th.ink_3)),
        Icons::Color => Some((glyph, hue(light, dark, look))),
    };
    let active = |page| {
        if look.panes == 1 {
            look.page == page
        } else {
            page == Page::STACK[look.panes as usize - 1]
        }
    };
    let blue = (0x1B7FE8, 0x5AA9F8);
    let green = (0x23915A, 0x55C48A);
    let amber = (0xD98A00, 0xF2B63C);
    let rose = (0xD63C5E, 0xF27A95);
    let violet = (0x7A55D6, 0xA98BF2);
    let item =
        |g, c: (u32, u32), label, on, count| row(glyph(g, c.0, c.1), label, on, count, look, th);
    div()
        .w(px(look.sidebar_width as f32))
        .h_full()
        .flex_none()
        .flex()
        .flex_col()
        .overflow_hidden()
        .px(px(10.))
        .child(div().h(px(52.)).flex_none())
        .child(row(
            glyph(Icon::Search, 0x57574F, 0xA3A29A),
            "Search",
            false,
            "⌘K",
            look,
            th,
        ))
        .child(
            item(Icon::Calendar, rose, "Daily Notes", active(Page::Daily), "")
                .on_click(go(Page::Daily)),
        )
        .child(item(Icon::SquareCheck, blue, "Tasks", false, "11"))
        .when(look.calendar, |d| d.child(calendar(th)))
        .child(group("Pinned", th))
        .child(
            item(
                Icon::Flag,
                amber,
                "Atlas Launch",
                active(Page::Project),
                "6",
            )
            .on_click(go(Page::Project)),
        )
        .child(
            item(Icon::Book, violet, "Reading", active(Page::Reading), "2")
                .on_click(go(Page::Reading)),
        )
        .child(group("Recent", th))
        .child(item(Icon::Person, rose, "Ana Ruiz", false, "7"))
        .child(item(Icon::Users, blue, "Design partners", false, "4"))
        .child(item(Icon::Page, green, "Pricing", false, "2"))
        .child(div().flex_1())
        .child(
            div()
                .h(px(44.))
                .flex_none()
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

fn segment(id: &'static str, glyph: Icon, on: bool, dark: bool, th: &Theme) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(32.))
        .h(px(26.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .cursor_pointer()
        .when(on, |d| {
            d.bg(if dark { th.ink.opacity(0.16) } else { th.paper })
                .when(!dark, |d| d.shadow_sm())
        })
        .child(icon(glyph, 16., if on { th.ink } else { th.ink_3 }))
}

fn top_bar(look: Look, open: &[Page], th: &Theme) -> Div {
    let last = open.len() - 1;
    let trail = open.iter().enumerate().flat_map(|(i, page)| {
        let name = div()
            .text_size(px(UI.size))
            .text_color(if i == last { th.ink } else { th.ink_3 })
            .when(i == last, |d| d.font_weight(FontWeight::MEDIUM))
            .child(page.title())
            .into_any_element();
        let arrow = (i < last).then(|| icon(Icon::ChevronRight, 14., th.ink_3).into_any_element());
        [Some(name), arrow].into_iter().flatten()
    });
    div()
        .h(px(52.))
        .flex_none()
        .px(px(16.))
        .flex()
        .items_center()
        .gap(px(6.))
        .child(icon(Icon::ArrowLeft, 16., th.ink_3))
        .child(div().w(px(6.)))
        .children(trail)
        .child(div().flex_1())
        .child(
            div()
                .p(px(2.))
                .flex()
                .rounded(px(8.))
                .bg(th.ink.opacity(0.06))
                .child(
                    segment("panes", Icon::Columns, look.panes > 1, look.dark, th)
                        .on_click(|_, _, cx| change(cx, |l| l.panes = l.panes.max(2))),
                )
                .child(
                    segment("single", Icon::Page, look.panes == 1, look.dark, th)
                        .on_click(|_, _, cx| change(cx, |l| l.panes = 1)),
                ),
        )
        .child(div().w(px(8.)))
        .child(icon(Icon::Pin, 16., th.ink_3))
        .child(div().w(px(6.)))
        .child(icon(Icon::SidebarRight, 16., th.ink_3))
}

fn sheet(look: Look, th: &Theme) -> Div {
    div()
        .bg(th.paper)
        .rounded(px(look.radius as f32))
        .when(look.shadow, |d| d.shadow(card_shadow()))
}

pub fn pane(which: Page, index: usize, open: &[Page], look: Look, th: &Theme) -> AnyElement {
    let stacked = open.len() > 1;
    let paper = Paper {
        look,
        th,
        next: open.get(index + 1).map(|p| p.title()),
    };
    div()
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .flex_col()
        .when(stacked, |d| {
            d.child(
                div()
                    .h(px(44.))
                    .flex_none()
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .justify_end()
                    .when(index > 0, |d| {
                        d.child(
                            div()
                                .id(("close", index))
                                .size(px(28.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(6.))
                                .cursor_pointer()
                                .hover(|d| d.bg(th.hover))
                                .on_click(|_, _, cx| change(cx, |l| l.panes -= 1))
                                .child(icon(Icon::Close, 16., th.ink_3)),
                        )
                    }),
            )
        })
        .child(
            div()
                .id(ElementId::from(("pane", index)))
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .map(|mut d| {
                    d.style().restrict_scroll_to_axis = Some(true);
                    d
                })
                .child(
                    div()
                        .w_full()
                        .max_w(px(look.page_width as f32))
                        .mx_auto()
                        .px(px(40.))
                        .pt(px(if stacked { 0. } else { 40. }))
                        .pb(px(72.))
                        .child(page(which, &paper)),
                ),
        )
        .into_any_element()
}

fn spine(which: Page, look: Look, th: &Theme) -> Div {
    div()
        .w(px(SPINE))
        .h_full()
        .flex_none()
        .pt(px(18.))
        .flex()
        .flex_col()
        .items_center()
        .text_size(px(12.))
        .line_height(px(14.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(th.ink_2)
        .bg(th.well)
        .when(look.cards(), |d| {
            d.rounded(px(look.radius as f32))
                .when(look.shadow, |d| d.shadow(card_shadow()))
        })
        .children(
            which
                .title()
                .chars()
                .map(|c| div().h(px(14.)).child(c.to_string())),
        )
}

fn panes(look: Look, open: &[Page], width: f32, th: &Theme) -> Div {
    let mut shown = open.len();
    while shown > 1
        && shown as f32 * look.pane_min as f32 + (open.len() - shown) as f32 * SPINE > width
    {
        shown -= 1;
    }
    let hidden = open.len() - shown;
    let cards = look.cards();
    let row = div()
        .flex_1()
        .min_h_0()
        .flex()
        .when(cards, |d| d.gap(px(look.pane_gap as f32)));
    let row = if look.layout == Layout::Card && !cards {
        sheet(look, th).flex_1().min_h_0().flex()
    } else {
        row
    };
    row.children(open.iter().enumerate().map(|(i, which)| {
        let line = !cards && i + 1 < open.len();
        let edge = |d: Div| d.when(line, |d| d.border_r_1().border_color(th.line));
        if i < hidden {
            let first = i == 0 && look.layout == Layout::Card && !cards;
            return edge(spine(*which, look, th))
                .when(first, |d| {
                    d.rounded_tl(px(look.radius as f32))
                        .rounded_bl(px(look.radius as f32))
                })
                .into_any_element();
        }
        let body = pane(*which, i, open, look, th);
        let frame = if cards { sheet(look, th) } else { div() };
        edge(frame.flex_1().min_w_0().h_full().flex())
            .child(body)
            .into_any_element()
    }))
}

pub fn card_shadow() -> Vec<BoxShadow> {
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let th = &theme(cx).clone();
        let look = *cx.global::<Look>();
        let chrome = look.chrome(th);
        let single = [look.page];
        let open = if look.panes == 1 {
            &single[..]
        } else {
            &Page::STACK[..look.panes as usize]
        };
        let width = f32::from(window.viewport_size().width) - look.sidebar_width as f32;
        let base = div().size_full().flex().font_family(".SystemUIFont");
        let main = div()
            .flex_1()
            .h_full()
            .min_w_0()
            .flex()
            .flex_col()
            .child(match look.layout {
                Layout::Flat => top_bar(look, open, th)
                    .border_b_1()
                    .border_color(th.line_soft),
                Layout::Card => top_bar(look, open, th),
            })
            .child(if look.stack() {
                deck(look, open, width - look.inset as f32, th, window, cx)
            } else {
                panes(look, open, width, th).into_any_element()
            });
        match look.layout {
            Layout::Flat => base
                .child(
                    sidebar(look, th)
                        .bg(chrome)
                        .border_r_1()
                        .border_color(th.ink.opacity(0.07)),
                )
                .child(main.bg(th.paper)),
            Layout::Card => base
                .bg(chrome)
                .child(sidebar(look, th))
                .child(main.pr(px(look.inset as f32)).pb(px(look.inset as f32))),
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
                Some((glyph, if on { th.ink } else { rgb(color).into() })),
                label,
                false,
                "",
                crate::look::TODAY,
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
