use gpui::{
    div, prelude::*, px, AnyElement, Context, MouseButton, MouseDownEvent, SharedString, StyledText,
};
use utopia_core::inline::plain_text;
use utopia_core::{BlockId, BlockKind};

use super::model::{DragPreview, DraggedBlock};
use super::{code_language, open_event, PageView, PageViewEvent, RowItem};
use crate::rich;
use crate::theme::{
    theme, BULLET_SIZE, BULLET_SLOT, CARET_SIZE, CARET_SLOT, COLLAPSED_RING, CONTENT_PADDING_X,
    MAX_VISUAL_DEPTH, ROW_GUTTER, THREAD_OFFSET, TODO_CHECK_SIZE, TODO_GAP, TODO_SIZE,
};

impl PageView {
    pub(super) fn render_rich(
        &self,
        text: &str,
        row_block: &BlockId,
        row: Option<RowItem>,
        min_h: f32,
        prefix: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.render_rich_with(text, row_block, row, min_h, prefix, None, true, cx)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_rich_with(
        &self,
        text: &str,
        row_block: &BlockId,
        row: Option<RowItem>,
        min_h: f32,
        prefix: usize,
        extra: Option<(std::ops::Range<usize>, gpui::HighlightStyle)>,
        named: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let th = theme(cx).clone();
        let rendered = {
            let store = &self.app.read(cx).store;
            let mut chip = |uid: &str| crate::reference::chip_state(store, uid, row_block);
            match extra {
                Some((range, style)) => {
                    rich::render_highlighted(text, &th, &mut chip, range, style)
                }
                None => rich::render(text, &th, &mut chip),
            }
        };
        self.rich_element(
            rendered,
            text.len(),
            row_block,
            row,
            min_h,
            prefix,
            named,
            cx,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_code(
        &self,
        text: &str,
        lang: Option<&str>,
        row_block: &BlockId,
        row: Option<RowItem>,
        min_h: f32,
        prefix: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let th = theme(cx).clone();
        let highlights = lang.map_or_else(Vec::new, |l| crate::syntax::highlights(l, text, 0, &th));
        let rendered = rich::render_verbatim(text, highlights);
        self.rich_element(
            rendered,
            text.len(),
            row_block,
            row,
            min_h,
            prefix,
            true,
            cx,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn rich_element(
        &self,
        rendered: rich::Rendered,
        source_len: usize,
        row_block: &BlockId,
        row: Option<RowItem>,
        min_h: f32,
        prefix: usize,
        named: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let th = theme(cx).clone();
        let styled =
            StyledText::new(rendered.text.clone()).with_highlights(rendered.highlights.clone());
        let layout = styled.layout().clone();
        let end = prefix + source_len;
        let row2 = row.clone();
        let links = rendered.links.iter().map(|(r, _)| r.clone()).collect();
        let chips = rendered.chips.clone();
        let rings = self.next_link.as_ref().map_or_else(Vec::new, |next| {
            rendered
                .links
                .iter()
                .filter(|(_, t)| next.matches(t))
                .map(|(r, _)| r.clone())
                .collect()
        });
        let text_sel = format!("text-{}", row_block.0);
        let mut root = div().flex_1().min_h(px(min_h));
        if named {
            root = root.debug_selector(move || text_sel.clone());
        }
        root.when(row.is_some(), |d| d.cursor_text())
            .child(
                rich::LinkText::new(styled, links)
                    .with_chips(chips, th.tag_bg)
                    .with_rings(rings, th.link_tint),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    let ix = layout.index_for_position(e.position);
                    if let Ok(i) = ix {
                        if let Some(link) = rendered.link_at(i).cloned() {
                            cx.stop_propagation();
                            this.follow(link, row2.as_ref(), e.modifiers.shift, window, cx);
                            return;
                        }
                    }
                    if let Some(r) = &row2 {
                        if e.modifiers.shift && this.shift_click_row(r, window, cx) {
                            cx.stop_propagation();
                            return;
                        }
                        let (Ok(i) | Err(i)) = ix;
                        let caret = (prefix + rendered.source_offset(i)).min(end);
                        cx.stop_propagation();
                        this.editor.update(cx, |e, cx| e.vim_click_entry(cx));
                        this.edit(
                            r.page.clone(),
                            r.block.clone(),
                            Some(caret),
                            None,
                            window,
                            cx,
                        );
                    }
                }),
            )
            .into_any_element()
    }

    pub(super) fn render_row(&self, ix: usize, r: &RowItem, cx: &mut Context<Self>) -> AnyElement {
        let th = theme(cx).clone();
        let density = crate::appearance::density(cx);
        let lh = density.line_height();
        let vpad = density.block_spacing() / 2.;
        let host = cx.entity_id();
        let editing = self.editor.read(cx).is_editing(host, &r.page, &r.block);
        let indent = self.indent_step(cx);
        let step = r.depth.min(MAX_VISUAL_DEPTH) as f32 * indent;
        let line = match r.kind {
            BlockKind::Heading(level) => crate::theme::heading_metrics(level).1,
            _ => lh,
        };
        let code = (r.kind == BlockKind::Code && !editing)
            .then(|| code_language(&r.text))
            .flatten();
        let (shown, prefix) = match &code {
            Some((_, body, skip)) => (*body, *skip),
            None => (r.text.as_str(), 0),
        };
        let row = r.clone();
        let content: AnyElement = if editing {
            self.editor.clone().into_any_element()
        } else if r.kind == BlockKind::Code {
            let lang = code.as_ref().map(|(l, _, _)| l.as_str());
            self.render_code(shown, lang, &r.block, Some(row.clone()), line, prefix, cx)
        } else {
            self.render_rich(shown, &r.block, Some(row.clone()), line, prefix, cx)
        };
        let hovered = self.hovered_row.as_ref() == Some(&r.block);
        let arrow = {
            let block = r.block.clone();
            let shown = r.has_children && (r.collapsed || hovered);
            div()
                .id(("arrow-slot", ix))
                .debug_selector(move || format!("caret-slot-{ix}"))
                .w(px(CARET_SLOT))
                .h(px(lh))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .when(r.has_children, |d| {
                    d.cursor_pointer().on_click(
                        cx.listener(move |this, _, _, cx| this.toggle_collapse(&block, cx)),
                    )
                })
                .when(shown, |d| {
                    d.child(
                        div()
                            .debug_selector(move || format!("arrow-{ix}"))
                            .text_size(px(CARET_SIZE))
                            .text_color(th.bullet)
                            .child(if r.collapsed { "▸" } else { "▾" }),
                    )
                })
        };
        let bullet = {
            let page = r.page.clone();
            let block = r.block.clone();
            let label: SharedString = plain_text(&r.text)
                .chars()
                .take(60)
                .collect::<String>()
                .into();
            let menu_page = page.clone();
            let menu_block = block.clone();
            div()
                .id(("bullet", ix))
                .debug_selector(|| format!("bullet-{}", r.block))
                .w(px(BULLET_SLOT))
                .h(px(lh))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .when(r.kind == BlockKind::Numbered, |d| {
                    d.text_size(px(crate::theme::BODY_SIZE))
                        .text_color(th.muted)
                        .child(format!("{}.", r.number))
                })
                .when(r.kind != BlockKind::Numbered, |d| {
                    d.child(drag_handle(ix, hovered, r, &th, lh))
                })
                .on_drag(
                    DraggedBlock {
                        page: page.clone(),
                        block: block.clone(),
                        label,
                    },
                    |d, _, _, cx| cx.new(|_| DragPreview(d.label.clone())),
                )
                .on_click(cx.listener(move |this, e: &gpui::ClickEvent, window, cx| {
                    if matches!(e, gpui::ClickEvent::Mouse(click) if click.up.button != MouseButton::Left) {
                        return;
                    }
                    this.editor.update(cx, |ed, cx| ed.end(cx));
                    if e.modifiers().shift
                        || e.modifiers().secondary()
                        || this.is_journal()
                        || Some(&page) != this.page().as_ref()
                    {
                        cx.emit(open_event(
                            page.clone(),
                            Some(block.clone()),
                            None,
                            &e.modifiers(),
                        ));
                    } else {
                        this.open(page.clone(), Some(block.clone()), cx);
                        this.focus_first(window, cx);
                    }
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |_, e: &MouseDownEvent, window, cx| {
                        cx.stop_active_drag(window);
                        cx.emit(PageViewEvent::BlockMenu {
                            page: menu_page.clone(),
                            block: menu_block.clone(),
                            position: e.position,
                        });
                        cx.stop_propagation();
                    }),
                )
        };
        let target = r.clone();
        let pad_x = if self.compact {
            crate::theme::SPACING[3]
        } else {
            CONTENT_PADDING_X
        };
        let row_gutter = if self.compact { 0. } else { ROW_GUTTER };
        let selected = self.is_block_selected(r);
        let pressed = r.clone();
        let dragged = r.clone();
        div()
            .id(("row", ix))
            .debug_selector(move || format!("row-{ix}"))
            .when(selected, |d| {
                d.bg(th.selection).child(
                    div()
                        .absolute()
                        .size_0()
                        .debug_selector(move || format!("row-selected-{ix}")),
                )
            })
            .capture_any_mouse_down(cx.listener(move |this, e: &MouseDownEvent, _, _| {
                if e.button == MouseButton::Left {
                    this.press_row(&pressed);
                }
            }))
            .on_mouse_move(
                cx.listener(move |this, e: &gpui::MouseMoveEvent, window, cx| {
                    this.drag_over_row(&dragged, e, window, cx)
                }),
            )
            .relative()
            .ml(px(row_gutter))
            .mr(px(pad_x))
            .py(px(vpad))
            .children((0..r.depth.min(MAX_VISUAL_DEPTH)).map(|k| {
                div()
                    .debug_selector(move || format!("thread-{ix}-{k}"))
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(k as f32 * indent + THREAD_OFFSET))
                    .w(px(1.))
                    .bg(th.line)
            }))
            .when(r.embed > 0, |d| {
                d.bg(th.well).border_l_2().border_color(th.line_soft)
            })
            .drag_over::<DraggedBlock>(move |s, _, _, _| s.border_b_2().border_color(th.link))
            .on_drop(
                cx.listener(move |this, d: &DraggedBlock, _, cx| this.drop_block(d, &target, cx)),
            )
            .on_hover(cx.listener({
                let id = r.block.clone();
                move |this, hovered: &bool, _, cx| {
                    let next = if *hovered {
                        Some(id.clone())
                    } else if this.hovered_row.as_ref() == Some(&id) {
                        None
                    } else {
                        this.hovered_row.clone()
                    };
                    if this.hovered_row != next {
                        this.hovered_row = next;
                        cx.notify();
                    }
                }
            }))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_start()
                    .pl(px(step))
                    .child(arrow)
                    .child(bullet)
                    .when(r.kind == BlockKind::Todo, |d| {
                        let row = r.clone();
                        d.child(
                            div()
                                .id(("todo", ix))
                                .debug_selector(|| format!("todo-{ix}"))
                                .size(px(TODO_SIZE))
                                .mr(px(TODO_GAP))
                                .mt(px((lh - TODO_SIZE) / 2.))
                                .rounded(px(crate::theme::RADIUS_CHIP))
                                .border_1()
                                .border_color(if r.checked { th.link } else { th.line_strong })
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .font_family(crate::theme::code_mono())
                                .text_size(px(TODO_CHECK_SIZE))
                                .when(r.checked, |d| d.bg(th.link).text_color(th.paper).child("✓"))
                                .on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.toggle_checked(&row, cx)
                                    }),
                                ),
                        )
                    })
                    .child({
                        let mut c = div()
                            .flex_1()
                            .min_w_0()
                            .debug_selector(|| format!("content-{ix}"));
                        c = match r.kind {
                            BlockKind::Heading(l) => c
                                .text_size(px(crate::theme::heading_metrics(l).0))
                                .line_height(px(crate::theme::heading_metrics(l).1))
                                .font_weight(gpui::FontWeight::SEMIBOLD),
                            BlockKind::Quote => c
                                .border_l_2()
                                .border_color(th.link)
                                .pl_2()
                                .text_color(th.ink_3)
                                .italic(),
                            BlockKind::Code => {
                                let card = c
                                    .bg(th.well)
                                    .border_1()
                                    .border_color(th.line)
                                    .rounded(px(crate::theme::RADIUS_CONTROL))
                                    .px_2()
                                    .py_1()
                                    .font_family(crate::theme::code_mono())
                                    .text_size(px(crate::theme::CODE_TEXT_SIZE));
                                match &code {
                                    Some((lang, _, _)) => card.child(
                                        div()
                                            .debug_selector(|| format!("code-language-{ix}"))
                                            .flex()
                                            .justify_end()
                                            .pb_0p5()
                                            .text_size(px(crate::theme::CAPTION_SIZE))
                                            .text_color(th.muted)
                                            .child(lang.clone()),
                                    ),
                                    None => card,
                                }
                            }
                            BlockKind::Todo if r.checked => c.text_color(th.muted).line_through(),
                            _ => c,
                        };
                        c.child(content)
                    })
                    .when(r.depth > MAX_VISUAL_DEPTH, |d| {
                        d.child(
                            div()
                                .ml_1()
                                .px_1()
                                .text_size(px(crate::theme::CAPTION_SIZE))
                                .text_color(th.ink_3)
                                .bg(th.line_soft)
                                .rounded(px(crate::theme::RADIUS_CHIP))
                                .child(format!("depth {}", r.depth)),
                        )
                    }),
            )
            .into_any_element()
    }
}
fn drag_handle(
    ix: usize,
    hovered: bool,
    r: &RowItem,
    th: &crate::theme::Theme,
    lh: f32,
) -> AnyElement {
    let cell = div()
        .w(px(BULLET_SLOT))
        .h(px(lh))
        .flex()
        .items_center()
        .justify_center();
    if hovered {
        let mut grip = div()
            .debug_selector(move || format!("grip-{ix}"))
            .flex()
            .flex_col()
            .gap(px(2.));
        for _ in 0..3 {
            grip = grip.child(
                div()
                    .flex()
                    .gap(px(2.))
                    .child(div().size(px(2.)).rounded_full().bg(th.bullet))
                    .child(div().size(px(2.)).rounded_full().bg(th.bullet)),
            );
        }
        return cell.child(grip).into_any_element();
    }
    if r.collapsed && r.has_children {
        return cell
            .child(
                div()
                    .debug_selector(move || format!("ring-{ix}"))
                    .size(px(COLLAPSED_RING))
                    .rounded_full()
                    .border_1()
                    .border_color(th.line_strong)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .debug_selector(move || format!("dot-{ix}"))
                            .size(px(BULLET_SIZE))
                            .rounded_full()
                            .bg(th.ink_3),
                    ),
            )
            .into_any_element();
    }
    cell.child(
        div()
            .debug_selector(move || format!("dot-{ix}"))
            .size(px(BULLET_SIZE))
            .rounded_full()
            .bg(th.bullet),
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::super::code_language;

    #[test]
    fn a_code_blocks_language_is_its_first_line_when_it_names_one() {
        let (lang, body, skip) = code_language("rust\nfn main() {}").expect("rust is a language");
        assert_eq!(lang, "rust");
        assert_eq!(body, "fn main() {}");
        assert_eq!(&"rust\nfn main() {}"[skip..], body);

        let (lang, body, _) = code_language("Rust  \nfn main() {}").unwrap();
        assert_eq!((lang.as_str(), body), ("Rust", "fn main() {}"));

        assert_eq!(
            code_language("sql\n").map(|(l, b, _)| (l, b)),
            Some(("sql".into(), ""))
        );

        for text in [
            "fn main() {}",
            "return\n1",
            "the quick brown fox\njumps",
            "",
            "rustup update\nx",
            "python3\nx",
            "averylongwordthatisnotalanguagename\ncode",
        ] {
            assert_eq!(code_language(text), None, "{text:?}");
        }
        assert!(!utopia_core::markdown::CODE_LANGUAGES.is_empty());
    }
}
