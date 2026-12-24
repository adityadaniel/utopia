use gpui::{
    anchored, deferred, div, point, prelude::*, px, AnyElement, Context, Corner, Div, MouseButton,
    MouseDownEvent, Window,
};
use utopia_core::outline;
use utopia_core::property::{PropertyIcon, PropertyIconChoices, ResolvedPropertyIcon};
use utopia_core::{BlockId, BlockKind, Command};

use super::model::{initials, title_case, Invalidation};
use super::PageView;
use crate::editor::EditTarget;
use crate::field::Goal;
use crate::icons::{icon, Icon, ICON_SIZE};
use crate::rich::LinkTarget;
use crate::theme::{
    menu_divider, theme, AVATAR_SIZE, AVATAR_TEXT, MENU_OFFSET, PROPERTY_GAP_BELOW_TITLE,
    PROPERTY_HOVER_BLEED, PROPERTY_ICON, PROPERTY_ICON_CHOICE, PROPERTY_ICON_CHOICE_GAP,
    PROPERTY_ICON_HIT_PAD, PROPERTY_ICON_MENU_WIDTH, PROPERTY_KEY_WIDTH,
    PROPERTY_KEY_WIDTH_COMPACT, PROPERTY_PADDING_Y, PROPERTY_ROW_MIN_HEIGHT, STATUS_DOT,
    STATUS_PILL_HEIGHT, STATUS_PILL_PADDING_X,
};

#[derive(Debug, Clone)]
pub(super) struct PropertyBlock {
    pub(super) block: BlockId,
    pub(super) key: String,
    pub(super) value: String,
    pub(super) kind: PropertyKind,
    pub(super) icon: ResolvedPropertyIcon,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PropertyKind {
    Status,
    LinkedStatus,
    Linked,
    Plain,
}

pub(super) fn leading_properties(
    st: &utopia_core::PageState,
    choices: &PropertyIconChoices,
    date_format: &utopia_core::DateFormat,
) -> Vec<PropertyBlock> {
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
        let is_status = key.eq_ignore_ascii_case("status");
        let kind = if is_status && utopia_core::inline::extract_refs(&value).is_empty() {
            PropertyKind::Status
        } else if sole_page_link(&value).is_none() {
            PropertyKind::Plain
        } else if is_status {
            PropertyKind::LinkedStatus
        } else {
            PropertyKind::Linked
        };
        let icon = choices.resolve(&key, &value, date_format);
        out.push(PropertyBlock {
            block: root,
            key,
            value,
            kind,
            icon,
        });
    }
    out
}

fn sole_page_link(value: &str) -> Option<String> {
    match utopia_core::inline::extract_refs(value).as_slice() {
        [only] if only.is_page_like() && value.trim() == &value[only.range.clone()] => {
            Some(only.target.clone())
        }
        _ => None,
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
    fn property_link(&self, title: String, cx: &mut Context<Self>) -> Div {
        div()
            .text_color(theme(cx).link)
            .cursor_pointer()
            .child(title.clone())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.follow(
                        LinkTarget::Page(title.clone()),
                        None,
                        e.modifiers.shift,
                        window,
                        cx,
                    );
                }),
            )
    }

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
        glyph: AnyElement,
        key_w: f32,
        th: &crate::theme::Theme,
    ) -> Div {
        div()
            .w(px(key_w))
            .flex_none()
            .flex()
            .items_center()
            .gap_1()
            .child(glyph)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(crate::theme::SMALL.size))
                    .text_color(th.ink_3)
                    .child(key.to_string()),
            )
    }

    pub(super) fn property_icon_button(
        &self,
        i: usize,
        p: &PropertyBlock,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let th = theme(cx).clone();
        let open = self.property_icon_menu.as_ref() == Some(&p.block);
        let block = p.block.clone();
        let hover_fill = th.selected;
        let drawn = p.icon.icon.name();
        div()
            .relative()
            .flex_none()
            .size(px(PROPERTY_ICON))
            .child(
                div()
                    .id(("property-icon", i))
                    .debug_selector(move || format!("property-icon-{i}"))
                    .size(px(PROPERTY_ICON + 2. * PROPERTY_ICON_HIT_PAD))
                    .m(px(-PROPERTY_ICON_HIT_PAD))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(crate::theme::RADIUS_CHIP))
                    .cursor_pointer()
                    .when(open, |d| d.bg(hover_fill))
                    .hover(move |d| d.bg(hover_fill))
                    .when(!open, |d| d.tooltip(crate::workspace::tip("Change icon")))
                    .child(
                        div()
                            .debug_selector(move || format!("property-icon-{i}-{drawn}"))
                            .size(px(PROPERTY_ICON))
                            .child(icon(
                                Icon::for_property(p.icon.icon),
                                PROPERTY_ICON,
                                if open { th.ink } else { th.ink_3 },
                            )),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.property_icon_menu = if open { None } else { Some(block.clone()) };
                            cx.notify();
                        }),
                    ),
            )
            .children(open.then(|| {
                deferred(
                    anchored()
                        .anchor(Corner::TopLeft)
                        .offset(point(
                            px(-PROPERTY_ICON_HIT_PAD),
                            px(PROPERTY_ICON + PROPERTY_ICON_HIT_PAD + MENU_OFFSET),
                        ))
                        .child(self.property_icon_popup(p, cx)),
                )
                .with_priority(1)
            }))
            .into_any_element()
    }

    pub(super) fn property_icon_popup(
        &self,
        p: &PropertyBlock,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let th = theme(cx).clone();
        let resolved = p.icon;
        let mut grid = div()
            .debug_selector(|| "property-icon-grid".into())
            .flex()
            .flex_wrap()
            .gap(px(PROPERTY_ICON_CHOICE_GAP));
        for (n, &choice) in PropertyIcon::ALL.iter().enumerate() {
            let selected = resolved.chosen && resolved.icon == choice;
            let key = p.key.clone();
            grid = grid.child(
                div()
                    .id(("property-icon-choice", n))
                    .debug_selector(move || format!("property-icon-choice-{}", choice.name()))
                    .size(px(PROPERTY_ICON_CHOICE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(crate::theme::RADIUS_CONTROL))
                    .cursor_pointer()
                    .when(selected, |d| d.bg(th.selected))
                    .hover(|d| d.bg(th.hover))
                    .tooltip(crate::workspace::tip(choice.label()))
                    .child(icon(
                        Icon::for_property(choice),
                        ICON_SIZE,
                        if selected { th.link } else { th.ink_3 },
                    ))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.choose_property_icon(&key, Some(choice), cx)
                    })),
            );
        }
        let key = p.key.clone();
        let automatic = div()
            .id("property-icon-automatic")
            .debug_selector(|| "property-icon-automatic".into())
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .py_1()
            .rounded(px(crate::theme::RADIUS_CONTROL))
            .text_size(px(crate::theme::CONTROL_SIZE))
            .text_color(th.ink)
            .cursor_pointer()
            .hover(|d| d.bg(th.hover))
            .child(icon(
                Icon::for_property(resolved.automatic),
                ICON_SIZE,
                th.ink_3,
            ))
            .child(div().flex_1().child("Automatic"))
            .children((!resolved.chosen).then(|| icon(Icon::Check, ICON_SIZE, th.link)))
            .on_click(cx.listener(move |this, _, _, cx| this.choose_property_icon(&key, None, cx)));
        div()
            .id("property-icon-menu")
            .debug_selector(|| "property-icon-menu".into())
            .occlude()
            .w(px(PROPERTY_ICON_MENU_WIDTH))
            .p_1()
            .flex()
            .flex_col()
            .gap_1()
            .bg(th.well)
            .border_1()
            .border_color(th.line)
            .rounded(px(crate::theme::RADIUS_CONTROL))
            .child(
                div()
                    .px_1()
                    .text_size(px(crate::theme::CAPTION_SIZE))
                    .text_color(th.muted)
                    .truncate()
                    .child(format!("Icon for {}", p.key)),
            )
            .child(grid)
            .child(menu_divider(&th))
            .child(automatic)
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.property_icon_menu = None;
                cx.notify();
            }))
    }

    pub(super) fn choose_property_icon(
        &mut self,
        key: &str,
        choice: Option<PropertyIcon>,
        cx: &mut Context<Self>,
    ) {
        self.property_icon_menu = None;
        self.app.update(cx, |app, cx| {
            let written = app.store.set_property_icon(key, choice);
            let written = app.report(written).flatten();
            if let Some(page) = written {
                app.changed(vec![page], true, cx);
            }
        });
        self.rebuild(cx);
        cx.notify();
    }

    pub fn close_property_icon_menu(&mut self, cx: &mut Context<Self>) -> bool {
        let was_open = self.property_icon_menu.take().is_some();
        if was_open {
            cx.notify();
        }
        was_open
    }

    pub fn property_icon_menu_open(&self) -> bool {
        self.property_icon_menu.is_some()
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
            .child(self.property_key_cell(&p.key, self.property_icon_button(i, p, cx), key_w, &th))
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
            PropertyKind::Status | PropertyKind::LinkedStatus => div()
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
                .child(match sole_page_link(&p.value) {
                    Some(title) => self
                        .property_link(title, cx)
                        .debug_selector(|| "property-status-link".into())
                        .text_size(px(crate::theme::SMALL.size)),
                    None => div()
                        .text_size(px(crate::theme::SMALL.size))
                        .text_color(th.ink)
                        .child(title_case(&p.value)),
                })
                .into_any_element(),
            PropertyKind::Linked => {
                let title = sole_page_link(&p.value).unwrap_or_else(|| p.value.clone());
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
                        self.property_link(title, cx)
                            .text_size(px(crate::theme::TAG.size)),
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
                    .border(px(crate::theme::EDIT_RING))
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
            .child(self.property_key_cell(
                "aliases",
                icon(Icon::List, PROPERTY_ICON, th.ink_3).into_any_element(),
                key_w,
                &th,
            ))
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
