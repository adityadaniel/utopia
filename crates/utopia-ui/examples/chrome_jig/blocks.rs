use gpui::{
    div, prelude::*, px, relative, AnyElement, Div, FontStyle, FontWeight, SharedString, StyledText,
};
use utopia_ui::icons::{icon, Icon};
use utopia_ui::rich::{render, source_highlights, ChipState, LinkTarget, LinkText};
use utopia_ui::syntax;
use utopia_ui::theme::{
    code_mono, count_chip, heading_metrics, label_mono, ref_type_label, Theme, BULLET_SIZE,
    BULLET_SLOT, CARET_SLOT, REFERENCE, THREAD_OFFSET, UI,
};
use utopia_ui::todo_box::todo_box;

use crate::look::Look;

#[derive(Clone, Copy)]
pub enum Kind {
    Text,
    Heading(u8),
    Todo(bool),
    Number(u32),
    Quote,
    Code(&'static str),
    File(&'static str),
    Hovered,
    Folded,
    Editing,
}

pub struct Block {
    kind: Kind,
    text: &'static str,
    kids: Vec<Block>,
}

pub fn b(kind: Kind, text: &'static str) -> Block {
    Block {
        kind,
        text,
        kids: Vec::new(),
    }
}

impl Block {
    pub fn with(mut self, kids: Vec<Block>) -> Self {
        self.kids = kids;
        self
    }
}

pub struct Paper<'a> {
    pub look: Look,
    pub th: &'a Theme,
    pub next: Option<&'static str>,
}

impl Paper<'_> {
    pub fn text(&self, source: &str) -> LinkText {
        let rendered = render(source, self.th, &mut |_| ChipState::Missing);
        let rings = rendered
            .links
            .iter()
            .filter(|(_, to)| matches!((to, self.next), (LinkTarget::Page(p), Some(n)) if p == n))
            .map(|(range, _)| range.clone())
            .collect();
        LinkText::new(
            StyledText::new(rendered.text).with_highlights(rendered.highlights),
            rendered.links.into_iter().map(|(range, _)| range).collect(),
        )
        .with_chips(rendered.chips, self.th.tag_bg)
        .with_rings(rings, self.th.link_tint)
    }

    fn line(&self) -> f32 {
        self.look.density.line_height() * self.look.text_size as f32 / 16.
    }

    fn slot(&self, width: f32) -> Div {
        div()
            .flex_none()
            .w(px(width))
            .h(px(self.line()))
            .flex()
            .items_center()
            .justify_center()
    }

    fn mark(&self, kind: Kind) -> AnyElement {
        let th = self.th;
        let dot = |color| div().size(px(BULLET_SIZE)).rounded_full().bg(color);
        match kind {
            Kind::Number(n) => div()
                .text_size(px(self.look.text_size as f32))
                .text_color(th.muted)
                .child(format!("{n}."))
                .into_any_element(),
            Kind::Folded => div()
                .size(px(12.))
                .rounded_full()
                .border_1()
                .border_color(th.line_strong)
                .flex()
                .items_center()
                .justify_center()
                .child(dot(th.ink_3))
                .into_any_element(),
            Kind::Hovered | Kind::Editing if self.look.states => {
                let column =
                    || {
                        div().flex().flex_col().gap(px(2.)).children(
                            (0..3).map(|_| div().size(px(2.)).rounded_full().bg(th.bullet)),
                        )
                    };
                div()
                    .flex()
                    .gap(px(2.))
                    .child(column())
                    .child(column())
                    .into_any_element()
            }
            _ => dot(th.bullet).into_any_element(),
        }
    }

    fn body(&self, block: &Block, id: &str) -> Div {
        let th = self.th;
        let size = self.look.text_size as f32;
        let base = div()
            .flex_1()
            .min_w_0()
            .text_size(px(size))
            .line_height(px(self.line()))
            .text_color(th.ink);
        match block.kind {
            Kind::Heading(level) => {
                let (size, line) = heading_metrics(level);
                base.text_size(px(size))
                    .line_height(px(line))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.text(block.text))
            }
            Kind::Todo(done) => base
                .flex()
                .gap(px(6.))
                .child(todo_box(
                    SharedString::from(format!("todo-{id}")),
                    done,
                    self.line(),
                    th,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .when(done, |d| d.text_color(th.muted).line_through())
                        .child(self.text(block.text)),
                ),
            Kind::Quote => base
                .flex()
                .child(div().flex_none().w(px(2.)).bg(th.link))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .pl(px(8.))
                        .text_color(th.ink_3)
                        .font_style_italic()
                        .child(self.text(block.text)),
                ),
            Kind::Code(lang) => base.child(
                div()
                    .relative()
                    .my(px(4.))
                    .px(px(8.))
                    .py(px(4.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(th.line)
                    .bg(th.code_bg)
                    .font_family(code_mono())
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .child(
                        StyledText::new(block.text)
                            .with_highlights(syntax::highlights(lang, block.text, 0, th)),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(4.))
                            .right(px(8.))
                            .font_family(".SystemUIFont")
                            .text_size(px(12.))
                            .text_color(th.muted)
                            .child(lang),
                    ),
            ),
            Kind::File(size) => base.child(
                div().flex().child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .px(px(8.))
                        .py(px(2.))
                        .rounded(px(6.))
                        .bg(th.line_soft)
                        .child(icon(Icon::Page, 16., th.ink_3))
                        .child(block.text)
                        .child(div().text_size(px(12.)).text_color(th.ink_3).child(size)),
                ),
            ),
            Kind::Editing if self.look.states => base.child(
                div()
                    .flex()
                    .child(
                        StyledText::new(block.text)
                            .with_highlights(source_highlights(block.text, th)),
                    )
                    .child(
                        div()
                            .ml(px(1.))
                            .mt(px(self.line() * 0.1))
                            .w(px(2.))
                            .h(px(self.line() * 0.8))
                            .bg(th.link),
                    ),
            ),
            _ => base.child(self.text(block.text)),
        }
    }

    pub fn outline(&self, blocks: &[Block], id: &str) -> Div {
        let th = self.th;
        let gap = self.look.density.block_spacing() / 2.;
        let step = self.look.indent.step();
        let left = THREAD_OFFSET.min(step - 1.);
        div()
            .flex()
            .flex_col()
            .children(blocks.iter().enumerate().map(|(i, block)| {
                let id = format!("{id}-{i}");
                let caret = match block.kind {
                    Kind::Folded => Some(Icon::ChevronRight),
                    Kind::Hovered if self.look.states => Some(Icon::ChevronDown),
                    _ => None,
                };
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .py(px(gap))
                            .child(
                                self.slot(CARET_SLOT)
                                    .children(caret.map(|c| icon(c, 12., th.bullet))),
                            )
                            .child(self.slot(BULLET_SLOT).child(self.mark(block.kind)))
                            .child(self.body(block, &id)),
                    )
                    .when(!block.kids.is_empty(), |d| {
                        d.child(
                            div()
                                .ml(px(left))
                                .pl(px(step - left - 1.))
                                .border_l_1()
                                .border_color(th.line)
                                .child(self.outline(&block.kids, &id)),
                        )
                    })
            }))
    }

    pub fn references(&self, scheduled: bool, groups: &[(&'static str, &[&'static str])]) -> Div {
        let th = self.th;
        let total = groups.iter().map(|(_, refs)| refs.len()).sum();
        div()
            .mt(px(24.))
            .rounded(px(10.))
            .border_1()
            .border_color(th.line)
            .bg(th.well)
            .child(
                div()
                    .min_h(px(45.))
                    .px(px(16.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(UI.size))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(th.ink)
                    .child("Linked references")
                    .child(count_chip(total, th).font_weight(FontWeight::NORMAL))
                    .when(scheduled, |d| {
                        d.child(ref_type_label("Scheduled for this day", th))
                    })
                    .child(div().flex_1())
                    .when(!scheduled, |d| d.child(icon(Icon::Filter, 16., th.ink_3))),
            )
            .children(groups.iter().map(|(title, refs)| {
                div()
                    .border_t_1()
                    .border_color(th.line)
                    .px(px(16.))
                    .py(px(10.))
                    .child(
                        div()
                            .text_size(px(UI.size))
                            .line_height(px(UI.line))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(th.ink)
                            .child(*title),
                    )
                    .children(refs.iter().map(|text| {
                        div()
                            .flex()
                            .child(
                                div()
                                    .flex_none()
                                    .w(px(BULLET_SLOT - 9.))
                                    .h(px(REFERENCE.line))
                                    .flex()
                                    .items_center()
                                    .child(
                                        div().size(px(BULLET_SIZE)).rounded_full().bg(th.bullet),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(REFERENCE.size))
                                    .line_height(px(REFERENCE.line))
                                    .text_color(th.ink_2)
                                    .child(self.text(text)),
                            )
                    }))
            }))
    }

    pub fn property(&self, glyph: Icon, key: &'static str, value: impl IntoElement) -> Div {
        let th = self.th;
        div()
            .min_h(px(36.))
            .flex()
            .items_center()
            .child(
                div()
                    .w(px(130.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(13.))
                    .text_color(th.ink_3)
                    .child(icon(glyph, 15., th.ink_3))
                    .child(key),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(14.))
                    .text_color(th.ink)
                    .child(value),
            )
    }

    pub fn status(&self, label: &'static str) -> Div {
        let th = self.th;
        div().flex().child(
            div()
                .h(px(26.))
                .px(px(10.))
                .flex()
                .items_center()
                .gap(px(6.))
                .rounded_full()
                .border_1()
                .border_color(th.line_strong)
                .text_size(px(13.))
                .child(div().size(px(7.)).rounded_full().bg(th.status_progress))
                .child(label),
        )
    }

    pub fn person(&self, initials: &'static str, name: &'static str) -> Div {
        let th = self.th;
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .size(px(22.))
                    .rounded_full()
                    .bg(th.tag_bg)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(10.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(th.tag_ink)
                    .child(initials),
            )
            .child(div().text_color(th.link).child(name))
    }

    pub fn weekday(&self, label: &'static str) -> Div {
        div()
            .font_family(label_mono())
            .text_size(px(12.))
            .line_height(px(20.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(self.th.muted)
            .child(label)
    }

    pub fn empty_day(&self, weekday: &'static str, date: &'static str, hovered: bool) -> Div {
        let th = self.th;
        let on = hovered && self.look.states;
        div()
            .h(px(44.))
            .mx(px(-8.))
            .px(px(8.))
            .flex()
            .items_center()
            .rounded(px(6.))
            .when(on, |d| d.bg(th.hover))
            .child(self.weekday(weekday).w(px(92.)).flex_none())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(17.))
                    .line_height(relative(1.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(th.ink)
                    .child(date),
            )
            .child(div().text_size(px(13.)).text_color(th.ink_3).child("Write"))
    }
}

trait Italic {
    fn font_style_italic(self) -> Self;
}

impl Italic for Div {
    fn font_style_italic(mut self) -> Self {
        self.text_style()
            .get_or_insert_with(Default::default)
            .font_style = Some(FontStyle::Italic);
        self
    }
}
