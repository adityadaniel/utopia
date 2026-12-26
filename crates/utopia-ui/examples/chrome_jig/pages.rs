use gpui::{div, prelude::*, px, rgb, Div, FontWeight, Hsla};
use utopia_ui::icons::{icon, Icon};
use utopia_ui::theme::today_pill;

use crate::blocks::{b, Kind, Paper};
use crate::look::{Icons, Look, Page};

const SYNC_CODE: &str = "fn merge(a: &Doc, b: &Doc) -> Doc {\n    let mut out = a.clone();\n    out.import(b.updates()); // never picks a winner\n    out\n}";

pub fn hue(light: u32, dark: u32, look: Look) -> Hsla {
    rgb(if look.dark { dark } else { light }).into()
}

fn title(p: &Paper, glyph: Icon, colors: (u32, u32), text: &'static str) -> Div {
    let size = p.look.title_size as f32;
    let color = if p.look.icons == Icons::Color {
        hue(colors.0, colors.1, p.look)
    } else {
        p.th.ink_3
    };
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .when(p.look.title_icon, |d| {
            d.child(icon(glyph, size * 0.8, color).flex_none())
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(size))
                .line_height(px(size * 1.27))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.th.ink)
                .child(text),
        )
}

fn rule(p: &Paper) -> Div {
    div().mt(px(32.)).mb(px(20.)).h(px(1.)).bg(p.th.line_soft)
}

fn daily(p: &Paper) -> Div {
    use Kind::*;
    let today = [
        b(Hovered, "Met with [[Ana Ruiz]] about the [[Atlas Launch]] timeline #planning").with(vec![
            b(Text, "She wants the beta in front of [[design partners]] by [[January 15th, 2027]], so the invite email and the feedback form have to be ready the week before"),
            b(Todo(false), "Draft the onboarding checklist for [[Atlas Launch]]"),
            b(Todo(true), "Send the pricing notes to [[Marco Bell]]"),
        ]),
        b(Text, "Read the [[Ink & Switch]] essay on **local-first** software. A merge nobody notices is worth more than a clever one #reading"),
        b(Editing, "Ask [[Marco Bell]] about the trial"),
    ];
    let before = [
        b(
            Todo(false),
            "Book the venue for the [[Atlas Launch]] party #events",
        ),
        b(Folded, "Notes on [[Ana Ruiz]]'s onboarding draft"),
        b(Text, "Pricing call recap").with(vec![
            b(Text, "The annual plan ^^keeps its price^^"),
            b(Text, "The team plan moves to per-seat billing #pricing"),
        ]),
    ];
    div()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(p.weekday("SATURDAY"))
                .child(today_pill("Today", p.th)),
        )
        .child(title(
            p,
            Icon::Calendar,
            (0xD63C5E, 0xF27A95),
            "December 26th, 2026",
        ))
        .child(div().h(px(8.)))
        .child(p.outline(&today, "today").ml(px(-29.)))
        .child(p.references(
            true,
            &[
                (
                    "Atlas Launch",
                    &["Beta goes out to [[design partners]] on **December 26th, 2026**"],
                ),
                (
                    "Ana Ruiz",
                    &["Check in on the beta feedback form **December 26th, 2026** #planning"],
                ),
            ],
        ))
        .child(rule(p))
        .child(p.empty_day("FRIDAY", "December 25th, 2026", false))
        .child(p.empty_day("THURSDAY", "December 24th, 2026", true))
        .child(rule(p))
        .child(p.weekday("WEDNESDAY"))
        .child(title(
            p,
            Icon::Calendar,
            (0xD63C5E, 0xF27A95),
            "December 23rd, 2026",
        ))
        .child(div().h(px(8.)))
        .child(p.outline(&before, "before").ml(px(-29.)))
}

fn project(p: &Paper) -> Div {
    use Kind::*;
    let blocks = [
        b(Text, "Ship the beta to ten [[design partners]], then open the waiting list #planning"),
        b(Heading(1), "This week"),
        b(Todo(true), "Freeze the file format"),
        b(Todo(false), "Write the known-issues page with [[Ana Ruiz]]").with(vec![
            b(Text, "Sync over a hotel network is the _slow_ case, see [the report](https://example.com/report)"),
        ]),
        b(Heading(2), "Launch order"),
        b(Number(1), "Invite email"),
        b(Number(2), "Feedback form, with `beta` as the source"),
        b(Number(3), "Public notes on [[January 15th, 2027]]"),
        b(Quote, "A merge nobody notices is worth more than a clever one."),
        b(Code("rust"), SYNC_CODE),
        b(File("2.4 MB"), "launch-plan.pdf"),
    ];
    let th = p.th;
    div()
        .child(title(p, Icon::Flag, (0xD98A00, 0xF2B63C), "Atlas Launch"))
        .child(
            div()
                .mt(px(16.))
                .mb(px(16.))
                .py(px(6.))
                .border_t_1()
                .border_b_1()
                .border_color(th.line_soft)
                .child(p.property(Icon::DashedCircle, "status", p.status("In Progress")))
                .child(p.property(Icon::Person, "owner", p.person("AR", "Ana Ruiz")))
                .child(p.property(Icon::Calendar, "due", p.text("[[January 15th, 2027]]")))
                .child(p.property(Icon::Tag, "area", p.text("#planning #events"))),
        )
        .child(p.outline(&blocks, "project").ml(px(-29.)))
        .child(p.references(
            false,
            &[
                (
                    "December 26th, 2026",
                    &[
                        "Met with [[Ana Ruiz]] about the **Atlas Launch** timeline #planning",
                        "Draft the onboarding checklist for **Atlas Launch**",
                    ],
                ),
                (
                    "Reading",
                    &["The sync essay belongs in the **Atlas Launch** notes"],
                ),
            ],
        ))
}

fn reading(p: &Paper) -> Div {
    use Kind::*;
    let blocks = [
        b(Heading(2), "Now"),
        b(Text, "[[Ink & Switch]]: local-first software").with(vec![
            b(Quote, "The network is optional, the data is yours."),
            b(Text, "Belongs in the [[Atlas Launch]] notes"),
        ]),
        b(
            Todo(false),
            "Finish the chapter on replicated data types #reading",
        ),
        b(Heading(2), "Later"),
        b(Folded, "Books on typography"),
        b(Text, "Essays from [[Marco Bell]]'s list"),
    ];
    div()
        .child(title(p, Icon::Book, (0x7A55D6, 0xA98BF2), "Reading"))
        .child(div().h(px(16.)))
        .child(p.outline(&blocks, "reading").ml(px(-29.)))
        .child(p.references(
            false,
            &[(
                "December 23rd, 2026",
                &["**Reading**: two chapters on merge semantics"],
            )],
        ))
}

fn person(p: &Paper) -> Div {
    use Kind::*;
    let blocks = [
        b(Text, "Runs onboarding for the [[Atlas Launch]] beta"),
        b(Text, "Prefers a short written note before a call"),
        b(
            Todo(false),
            "Send Ana the list of [[design partners]] #planning",
        ),
        b(Heading(2), "Last talked about"),
        b(Text, "What a new user sees in the first minute").with(vec![
            b(Text, "One page, already open, with the cursor in it"),
            b(Text, "No tour. The sample notes explain themselves"),
        ]),
    ];
    simple(p, Icon::Person, "Ana Ruiz", &blocks, "person")
}

fn partners(p: &Paper) -> Div {
    use Kind::*;
    let blocks = [
        b(Text, "Ten teams that try the beta before anyone else"),
        b(Number(1), "A studio of four that writes everything down"),
        b(Number(2), "A teacher who plans each term in an outline"),
        b(Number(3), "A lab that shares one graph over a slow network"),
        b(Todo(false), "Ask [[Marco Bell]] for two more names"),
        b(Quote, "I want to open it and just start to type."),
    ];
    simple(p, Icon::Star, "Design partners", &blocks, "partners")
}

fn essay(p: &Paper) -> Div {
    use Kind::*;
    let blocks = [
        b(Text, "An essay on **local-first** software #reading"),
        b(Quote, "The network is optional, the data is yours."),
        b(Heading(2), "What to keep"),
        b(Text, "The file on the disk is the real copy"),
        b(Text, "A merge must never lose a line that a person wrote"),
        b(Todo(true), "Write the short version for [[Atlas Launch]]"),
    ];
    simple(p, Icon::Book, "Ink & Switch", &blocks, "essay")
}

fn simple(
    p: &Paper,
    glyph: Icon,
    name: &'static str,
    blocks: &[crate::blocks::Block],
    id: &'static str,
) -> Div {
    div()
        .child(title(p, glyph, (0x2E8B57, 0x55C48A), name))
        .child(div().h(px(16.)))
        .child(p.outline(blocks, id).ml(px(-29.)))
}

pub fn page(which: Page, p: &Paper) -> Div {
    match which {
        Page::Daily => daily(p),
        Page::Project => project(p),
        Page::Reading => reading(p),
        Page::Person => person(p),
        Page::Partners => partners(p),
        Page::Essay => essay(p),
    }
}
