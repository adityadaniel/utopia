use gpui::{div, prelude::*, px, AnyElement, Context, Div, MouseButton, MouseDownEvent, Window};
use utopia_core::outline;
use utopia_core::{BlockId, BlockKind, Command};

use super::model::{initials, title_case, Invalidation};
use super::PageView;
use crate::editor::EditTarget;
use crate::field::Goal;
use crate::icons::{icon, Icon};
use crate::rich::LinkTarget;
use crate::theme::{
    theme, AVATAR_SIZE, AVATAR_TEXT, PROPERTY_GAP_BELOW_TITLE, PROPERTY_HOVER_BLEED, PROPERTY_ICON,
    PROPERTY_KEY_WIDTH, PROPERTY_KEY_WIDTH_COMPACT, PROPERTY_PADDING_Y, PROPERTY_ROW_MIN_HEIGHT,
    STATUS_DOT, STATUS_PILL_HEIGHT, STATUS_PILL_PADDING_X,
};

#[derive(Debug, Clone)]
pub(super) struct PropertyBlock {
    pub(super) block: BlockId,
    pub(super) key: String,
    pub(super) value: String,
    pub(super) kind: PropertyKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PropertyKind {
    Status,
    Linked,
    Plain,
}

pub(super) fn leading_properties(st: &utopia_core::PageState) -> Vec<PropertyBlock> {
    let mut out = Vec::new();
    for root in st.live_roots() {
        let Some(b) = st.block(&root) else { break };
        let Some((key, range)) = page_attribute(b.kind, &b.text) else {
            break;
        };
        if st.has_live_children(&root) {
            break;
        }
        let value = b.text[range].to_string();
        let kind = if key.eq_ignore_ascii_case("status") {
            PropertyKind::Status
        } else {
            let refs = utopia_core::inline::extract_refs(&value);
            if refs.len() == 1
                && refs[0].is_page_like()
                && value.trim() == &value[refs[0].range.clone()]
            {
                PropertyKind::Linked
            } else {
                PropertyKind::Plain
            }
        };
        out.push(PropertyBlock {
            block: root,
            key,
            value,
            kind,
        });
    }
    out
}

pub(super) fn property_icon(kind: PropertyKind) -> Option<Icon> {
    match kind {
        PropertyKind::Status => Some(Icon::DashedCircle),
        PropertyKind::Linked => Some(Icon::Person),
        PropertyKind::Plain => None,
    }
}

pub(super) fn page_attribute(
    kind: BlockKind,
    text: &str,
) -> Option<(String, std::ops::Range<usize>)> {
    if kind == BlockKind::Code {
        return None;
    }
    utopia_core::inline::attribute(text)
}

impl PageView {
    pub(super) fn render_properties(&self, cx: &mut Context<Self>) -> AnyElement {
        let th = theme(cx).clone();
        let key_w = if self.compact {
            PROPERTY_KEY_WIDTH_COMPACT
        } else {
            PROPERTY_KEY_WIDTH
        };
        let mut bar = div()
            .debug_selector(|| "properties-bar".into())
            .mt(px(PROPERTY_GAP_BELOW_TITLE - 4.))
            .py(px(PROPERTY_PADDING_Y))
            .border_t_1()
            .border_b_1()
            .border_color(th.line_soft)
            .flex()
            .flex_col();
        for (i, p) in self.header.properties.iter().enumerate() {
            bar = bar.child(self.render_property_row(i, p, key_w, cx));
        }
        if let Some(pending) = &self.pending_property {
            if !self.header.properties.iter().any(|p| &p.block == pending) {
                bar = bar.child(self.render_property_edit(cx));
            }
        }
        if let Some(editing) = &self.property_edit {
            if !self.header.properties.iter().any(|p| &p.block == editing)
                && self.pending_property.as_ref() != Some(editing)
            {
                bar = bar.child(self.render_property_edit(cx));
            }
        }
        bar = bar.child(self.render_alias_row(key_w, cx));
        bar = bar.child(self.render_add_property(cx));
        bar.into_any_element()
    }

    pub(super) fn property_key_cell(
        &self,
        key: &str,
        glyph: Option<Icon>,
        key_w: f32,
        th: &crate::theme::Theme,
    ) -> Div {
        div()
            .w(px(key_w))
            .flex_none()
            .flex()
            .items_center()
            .gap_1()
            .child(match glyph {
                Some(glyph) => icon(glyph, PROPERTY_ICON, th.ink_3).into_any_element(),
                None => div().size(px(PROPERTY_ICON)).flex_none().into_any_element(),
            })
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(crate::theme::SMALL.size))
                    .text_color(th.ink_3)
                    .child(key.to_string()),
            )
    }

    pub(super) fn render_property_row(
        &self,
        i: usize,
        p: &PropertyBlock,
        key_w: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let th = theme(cx).clone();
        if self.property_edit.as_ref() == Some(&p.block) {
            return self.render_property_edit(cx);
        }
        let block = p.block.clone();
        div()
            .id(("property", i))
            .debug_selector(move || format!("property-{i}"))
            .mx(px(-PROPERTY_HOVER_BLEED))
            .px(px(PROPERTY_HOVER_BLEED))
            .min_h(px(PROPERTY_ROW_MIN_HEIGHT))
            .rounded(px(crate::theme::RADIUS_CONTROL))
            .flex()
            .items_center()
            .gap_2()
            .hover(|d| d.bg(th.hover))
            .cursor_pointer()
            .child(self.property_key_cell(&p.key, property_icon(p.kind), key_w, &th))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .child(self.render_property_value(p, cx)),
            )
            .on_click(
                cx.listener(move |this, _, window, cx| {
                    this.edit_property(block.clone(), window, cx)
                }),
            )
            .into_any_element()
    }

    pub(super) fn render_property_value(
        &self,
        p: &PropertyBlock,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let th = theme(cx).clone();
        match p.kind {
            PropertyKind::Status => div()
                .debug_selector(|| "property-status".into())
                .h(px(STATUS_PILL_HEIGHT))
                .flex()
                .items_center()
                .gap_1()
                .px(px(STATUS_PILL_PADDING_X))
                .rounded_full()
                .border_1()
                .border_color(th.line_strong)
                .bg(th.paper)
                .child(
                    div()
                        .size(px(STATUS_DOT))
                        .flex_none()
                        .rounded_full()
                        .bg(th.status_progress),
                )
                .child(
                    div()
                        .text_size(px(crate::theme::SMALL.size))
                        .text_color(th.ink)
                        .child(title_case(&p.value)),
                )
                .into_any_element(),
            PropertyKind::Linked => {
                let title = utopia_core::inline::extract_refs(&p.value)
                    .first()
                    .map(|r| r.target.clone())
                    .unwrap_or_else(|| p.value.clone());
                let follow = title.clone();
                div()
                    .debug_selector(|| "property-avatar-row".into())
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .debug_selector(|| "property-avatar".into())
                            .size(px(AVATAR_SIZE))
                            .flex_none()
                            .rounded_full()
                            .bg(th.tag_bg)
                            .text_color(th.tag_ink)
                            .text_size(px(AVATAR_TEXT))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(initials(&title)),
                    )
                    .child(
                        div()
                            .text_size(px(crate::theme::TAG.size))
                            .text_color(th.link)
                            .cursor_pointer()
                            .child(title)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                                    cx.stop_propagation();
                                    this.follow(
                                        LinkTarget::Page(follow.clone()),
                                        None,
                                        e.modifiers.shift,
                                        window,
                                        cx,
                                    );
                                }),
                            ),
                    )
                    .into_any_element()
            }
            PropertyKind::Plain => {
                let line = crate::appearance::density(cx).line_height();
                div()
                    .text_size(px(crate::theme::TAG.size))
                    .child(self.render_rich(&p.value, &p.block, None, line, 0, cx))
                    .into_any_element()
            }
        }
    }

    pub(super) fn render_property_edit(&self, cx: &mut Context<Self>) -> AnyElement {
        let th = theme(cx).clone();
        div()
            .debug_selector(|| "property-edit".into())
            .mx(px(-PROPERTY_HOVER_BLEED))
            .px(px(PROPERTY_HOVER_BLEED))
            .min_h(px(PROPERTY_ROW_MIN_HEIGHT))
            .flex()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .rounded(px(crate::theme::RADIUS_CONTROL))
                    .border(px(1.5))
                    .border_color(th.link)
                    .bg(th.paper)
                    .px_1()
                    .py_0p5()
                    .child(self.editor.clone()),
            )
            .into_any_element()
    }

    pub(super) fn render_alias_row(&self, key_w: f32, cx: &mut Context<Self>) -> AnyElement {
        let th = theme(cx).clone();
        let mut value = div().flex().flex_wrap().items_center().gap_1();
        for (i, a) in self.header.aliases.iter().enumerate() {
            let alias = a.clone();
            value = value.child(
                div()
                    .id(("alias", i))
                    .debug_selector(move || format!("alias-{i}"))
                    .h(px(crate::theme::AVATAR_SIZE))
                    .flex()
                    .items_center()
                    .px_2()
                    .rounded(px(crate::theme::RADIUS_CHIP))
                    .bg(th.line_soft)
                    .text_size(px(crate::theme::SMALL.size))
                    .text_color(th.muted)
                    .cursor_pointer()
                    .hover(|s| s.bg(th.hover).text_color(th.ink))
                    .child(format!("{a} ×"))
                    .on_click(cx.listener(move |this, _, _, cx| this.remove_alias(&alias, cx))),
            );
        }
        value = match &self.alias_input {
            Some(input) => value.child(
                div()
                    .w(px(crate::theme::PROPERTY_ALIAS_WIDTH))
                    .px_1()
                    .border_1()
                    .border_color(th.link)
                    .rounded(px(crate::theme::RADIUS_CHIP))
                    .child(input.clone()),
            ),
            None => value.child(
                self.button("add-alias", "Add alias", cx)
                    .debug_selector(|| "add-alias".into())
                    .on_click(cx.listener(|this, _, window, cx| this.start_alias(window, cx))),
            ),
        };
        div()
            .debug_selector(|| "property-aliases".into())
            .mx(px(-PROPERTY_HOVER_BLEED))
            .px(px(PROPERTY_HOVER_BLEED))
            .min_h(px(PROPERTY_ROW_MIN_HEIGHT))
            .flex()
            .items_center()
            .gap_2()
            .child(self.property_key_cell("aliases", Some(Icon::List), key_w, &th))
            .child(value)
            .into_any_element()
    }

    pub(super) fn render_add_property(&self, cx: &mut Context<Self>) -> AnyElement {
        let th = theme(cx).clone();
        let mut row = div()
            .debug_selector(|| "add-property-row".into())
            .min_h(px(PROPERTY_ROW_MIN_HEIGHT))
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .id("add-property")
                    .debug_selector(|| "add-property".into())
                    .h(px(crate::theme::PROPERTY_CONTROL_HEIGHT))
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .rounded(px(crate::theme::RADIUS_CONTROL))
                    .text_size(px(crate::theme::SMALL.size))
                    .text_color(th.ink_3)
                    .cursor_pointer()
                    .hover(|d| d.bg(th.hover).text_color(th.ink))
                    .child(icon(Icon::Plus, crate::icons::ICON_SIZE, th.ink_3))
                    .child("Add property")
                    .on_click(cx.listener(|this, _, window, cx| this.add_property(window, cx))),
            )
            .child(div().flex_1());
        if let Some((date, label)) = self.header.first_mentioned.clone() {
            row = row.child(
                div()
                    .debug_selector(|| "first-mentioned".into())
                    .flex()
                    .items_center()
                    .gap_1()
                    .text_size(px(crate::theme::CAPTION_SIZE))
                    .text_color(th.muted)
                    .child("First mentioned")
                    .child(
                        div()
                            .text_color(th.link)
                            .cursor_pointer()
                            .child(label)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                                    this.pick_date(date, e.modifiers.shift, window, cx)
                                }),
                            ),
                    ),
            );
        }
        row.into_any_element()
    }

    pub(super) fn block_text_len(&self, block: &BlockId, cx: &mut Context<Self>) -> usize {
        let Some(page) = self.page() else { return 0 };
        self.app.update(cx, |app, _| {
            app.store
                .page_state(&page)
                .ok()
                .and_then(|st| st.block(block).map(|b| b.text.len()))
                .unwrap_or(0)
        })
    }

    pub(super) fn indent_reaches_a_property(&self, t: &EditTarget, cx: &mut Context<Self>) -> bool {
        if self.page().as_ref() != Some(&t.page) {
            return false;
        }
        let zoom = self.zoom();
        let properties: Vec<BlockId> = self
            .header
            .properties
            .iter()
            .map(|p| p.block.clone())
            .collect();
        self.app.update(cx, |app, _| {
            let collapsed = app.store.collapsed_set().clone();
            let Ok(st) = app.store.page_state(&t.page) else {
                return true;
            };
            let rows = st.visible_rows(zoom.as_ref(), &|b| collapsed.contains(b));
            match rows.iter().position(|(r, _)| r == &t.block) {
                Some(0) | None => true,
                Some(ix) => properties.contains(&rows[ix - 1].0),
            }
        })
    }

    pub(super) fn property_blocks(&self) -> Vec<BlockId> {
        let mut out: Vec<BlockId> = self
            .header
            .properties
            .iter()
            .map(|p| p.block.clone())
            .collect();
        for block in [&self.pending_property, &self.property_edit]
            .into_iter()
            .flatten()
        {
            if !out.contains(block) {
                out.push(block.clone());
            }
        }
        out
    }

    pub(super) fn is_property_block(&self, block: &BlockId) -> bool {
        self.header.properties.iter().any(|p| &p.block == block)
            || self.pending_property.as_ref() == Some(block)
            || self.property_edit.as_ref() == Some(block)
    }

    pub(super) fn is_last_property(&self, block: &BlockId) -> bool {
        self.property_blocks().last() == Some(block)
    }

    pub(super) fn edit_property(
        &mut self,
        block: BlockId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let len = self.block_text_len(&block, cx);
        self.edit_property_at(block, Some(len), None, window, cx);
    }

    pub(super) fn edit_property_at(
        &mut self,
        block: BlockId,
        caret: Option<usize>,
        goal: Option<Goal>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(page) = self.page() else { return };
        self.edit(page, block, caret, goal, window, cx);
        cx.notify();
    }

    pub(super) fn add_property(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.page() else { return };
        let after = self.header.properties.last().map(|p| p.block.clone());
        let id = BlockId::new();
        self.app.update(cx, |app, cx| {
            let r = app.store.execute(
                &page,
                vec![Command::InsertBlock {
                    id: id.clone(),
                    parent: None,
                    after,
                    text: String::new(),
                    kind: BlockKind::Bullet,
                }],
                utopia_store::EditOpts {
                    coalesce: Some(id.clone()),
                    ..Default::default()
                },
            );
            app.report(r);
            app.changed(vec![page.clone()], true, cx);
        });
        self.pending_property = Some(id.clone());
        self.edit_property_at(id, Some(0), None, window, cx);
    }

    pub(super) fn finish_property_edit(&mut self, cx: &mut Context<Self>) {
        let Some(block) = self.property_edit.take() else {
            return;
        };
        self.finish_property_block(block, cx);
    }

    pub(super) fn finish_property_block(&mut self, block: BlockId, cx: &mut Context<Self>) {
        if self.pending_property.as_ref() == Some(&block) {
            self.pending_property = None;
        }
        let Some(page) = self.page() else { return };
        let text = self.app.update(cx, |app, _| {
            app.store
                .page_state(&page)
                .ok()
                .and_then(|st| st.block(&block).map(|b| b.text.clone()))
        });
        if !text.as_deref().is_some_and(|t| t.trim().is_empty()) {
            return;
        }
        let now = self.app.read(cx).store.now();
        self.app.update(cx, |app, cx| {
            let plan = app
                .store
                .page_state(&page)
                .ok()
                .and_then(|st| outline::delete_subtree(st, &block, now).ok());
            if let Some(plan) = plan {
                let r = app.store.execute_plan(&page, plan, None);
                app.report(r);
                app.changed(vec![page.clone()], true, cx);
            }
        });
        self.cycle.invalidate(Invalidation::rows());
    }

    pub(super) fn focus_body(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_first(window, cx);
    }
}
