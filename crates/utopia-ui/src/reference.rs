//! One reference row (FR-3.1): the path above it, a bullet, the referencing block rendered
//! the way an outline row is — marks, page chips and `((block))` chips inside one shaped
//! text (§13.4) — and its first children inline (LR-4). Linked References and the right
//! sidebar's References tab share it (RS-1), so a reference reads the same wherever it is
//! shown and the two cannot drift.

use std::ops::Range;

use gpui::{
    div, prelude::*, px, AnyElement, Context, Div, ElementId, Entity, MouseButton, StyledText,
    Window,
};
use utopia_core::{BlockId, BlockKind, PageId};
use utopia_store::{BlockRefStatus, RefChild, RefHit, Store};

use crate::rich::{self, ChipState, LinkTarget};
use crate::theme::{
    code_mono, Theme, CAPTION_SIZE, CODE_TEXT_SIZE, EDIT_RING, RADIUS_CONTROL, REFERENCE, SPACING,
    TODO_GAP,
};
use crate::todo_box::todo_box;
use utopia_core::markdown::code_language;

/// How a `((uid))` chip should look in a row of `store` (FR-4.3, FR-4.7, AC-4.5).
pub fn chip_state(store: &Store, uid: &str, row_block: &BlockId) -> ChipState {
    if uid == row_block.as_str() {
        return ChipState::Cyclic;
    }
    match store.block_ref_status(uid) {
        Ok(BlockRefStatus::Live { text, .. }) => ChipState::Live(text),
        Ok(BlockRefStatus::Deleted { .. }) => ChipState::Deleted,
        _ => ChipState::Missing,
    }
}

/// What a row shows besides the referencing block: the children drawn under it (LR-4).
pub struct RefRow<'a> {
    pub hit: &'a RefHit,
    /// The first children of the referencing block and how many more there are (LR-4).
    pub children: &'a [RefChild],
    pub hidden: usize,
    pub editing: Option<InPlace>,
}

pub struct InPlace {
    pub child: Option<usize>,
    pub editor: AnyElement,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefSpot {
    pub ix: usize,
    pub page: PageId,
    pub hit: BlockId,
    pub block: BlockId,
}

impl<'a> RefRow<'a> {
    /// A row on its own, with no inline children: what the right sidebar's References tab
    /// shows (RS-1). The group above it already names the page.
    pub fn alone(hit: &'a RefHit) -> Self {
        Self {
            hit,
            children: &[],
            hidden: 0,
            editing: None,
        }
    }
}

/// What a row's clicks do. A page view and the workspace each have their own idea of
/// "open this page here" (a `PageView` emits an event, the workspace switches panes), so the
/// row calls back into the view that hosts it instead of hard-coding one.
pub trait RefRowHost: Sized {
    const EDITS_IN_PLACE: bool = false;

    /// The row itself was clicked: show `page` with `block` focused.
    fn open_reference(
        &mut self,
        page: PageId,
        block: BlockId,
        shift: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    );

    /// A path part above the row was clicked (LR-3): show `page`, focused on `block` when
    /// the part names an ancestor.
    fn open_reference_page(
        &mut self,
        page: PageId,
        block: Option<BlockId>,
        shift: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    );

    /// A chip inside the row was clicked: follow the page/block it names.
    fn follow_reference(
        &mut self,
        target: LinkTarget,
        shift: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    );

    /// The "+N more" chip was clicked (LR-4): show the rest of the block's children. A host
    /// that never draws the chip (the sidebar's References tab) does nothing.
    fn expand_reference_children(
        &mut self,
        _block: &BlockId,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
    }

    fn tick_reference(
        &mut self,
        page: PageId,
        block: BlockId,
        checked: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    );

    fn edit_reference(
        &mut self,
        spot: RefSpot,
        _caret: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_reference(spot.page, spot.block, false, window, cx)
    }
}

/// One block body, shaped and bound to its layout so a click can tell a chip from prose.
struct Body {
    element: AnyElement,
    layout: gpui::TextLayout,
    rendered: rich::Rendered,
    prefix: usize,
    source_len: usize,
}

struct Tick<H> {
    host: Entity<H>,
    page: PageId,
    block: BlockId,
}

fn to_do_box<H: RefRowHost + 'static>(
    kind: BlockKind,
    checked: bool,
    id: String,
    th: &Theme,
    tick: Tick<H>,
) -> Option<AnyElement> {
    (kind == BlockKind::Todo).then(|| {
        let selector = id.clone();
        todo_box(ElementId::Name(id.into()), checked, REFERENCE.line, th)
            .debug_selector(move || selector.clone())
            .mr(px(TODO_GAP))
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                let Tick { host, page, block } = &tick;
                host.update(cx, |this, cx| {
                    this.tick_reference(page.clone(), block.clone(), !checked, window, cx)
                });
            })
            .into_any_element()
    })
}

fn text_look(d: Div, kind: BlockKind, checked: bool, th: &Theme) -> Div {
    match kind {
        BlockKind::Todo if checked => d.text_color(th.muted).line_through(),
        BlockKind::Heading(_) => d.text_color(th.ink).font_weight(gpui::FontWeight::SEMIBOLD),
        BlockKind::Quote => d
            .border_l_2()
            .border_color(th.link)
            .pl_2()
            .text_color(th.ink_3)
            .italic(),
        BlockKind::Code => d
            .bg(th.code_bg)
            .border_1()
            .border_color(th.line)
            .rounded(px(RADIUS_CONTROL))
            .px_2()
            .py_1()
            .font_family(code_mono())
            .text_size(px(CODE_TEXT_SIZE)),
        _ => d,
    }
}

fn kind_name(kind: BlockKind) -> &'static str {
    match kind {
        BlockKind::Heading(_) => "heading",
        BlockKind::Quote => "quote",
        BlockKind::Code => "code",
        _ => "body",
    }
}

fn body(
    text: &str,
    kind: BlockKind,
    selector: String,
    block: &BlockId,
    theme: &Theme,
    store: &Store,
    self_titles: &[String],
) -> Body {
    let code = (kind == BlockKind::Code).then(|| match code_language(text) {
        Some((lang, shown, skip)) => (Some(lang), shown, skip),
        None => (None, text, 0),
    });
    let prefix = code.as_ref().map_or(0, |(_, _, skip)| *skip);
    let rendered = match &code {
        Some((lang, shown, _)) => rich::render_verbatim(
            shown,
            lang.as_deref()
                .map_or_else(Vec::new, |l| crate::syntax::highlights(l, shown, 0, theme)),
        ),
        None => rich::render_self(
            text,
            theme,
            &mut |uid| chip_state(store, uid, block),
            self_titles,
        ),
    };
    let styled =
        StyledText::new(rendered.text.clone()).with_highlights(rendered.highlights.clone());
    let layout = styled.layout().clone();
    let links: Vec<Range<usize>> = rendered.links.iter().map(|(r, _)| r.clone()).collect();
    let chips = rendered.chips.clone();
    let language = code.and_then(|(lang, _, _)| lang).map(|lang| {
        div()
            .flex()
            .justify_end()
            .text_size(px(CAPTION_SIZE))
            .text_color(theme.muted)
            .child(lang)
    });
    Body {
        element: div()
            .flex_1()
            .min_w_0()
            .children(language)
            .child(
                div()
                    .debug_selector(move || selector)
                    .child(rich::LinkText::new(styled, links).with_chips(chips, theme.tag_bg)),
            )
            .into_any_element(),
        layout,
        rendered,
        prefix,
        source_len: text.len(),
    }
}

struct Line<H> {
    host: Entity<H>,
    spot: RefSpot,
}

#[allow(clippy::too_many_arguments)]
fn text_cell<H: RefRowHost + 'static>(
    cell: Div,
    kind: BlockKind,
    checked: bool,
    body: Body,
    editor: Option<AnyElement>,
    ring: String,
    th: &Theme,
    line: Line<H>,
) -> AnyElement {
    if let Some(editor) = editor {
        return cell
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .debug_selector(move || ring)
                    .mx(px(-(SPACING[0] + EDIT_RING)))
                    .my(px(-EDIT_RING))
                    .px(px(SPACING[0]))
                    .border(px(EDIT_RING))
                    .border_color(th.link)
                    .bg(th.paper)
                    .rounded(px(RADIUS_CONTROL))
                    .child(editor),
            )
            .into_any_element();
    }
    let Body {
        element,
        layout,
        rendered,
        prefix,
        source_len,
    } = body;
    text_look(cell, kind, checked, th)
        .when(H::EDITS_IN_PLACE, |d| d.cursor_text())
        .child(element)
        .on_mouse_down(MouseButton::Left, move |e, window, cx| {
            cx.stop_propagation();
            let Line { host, spot } = &line;
            let at = layout.index_for_position(e.position);
            if let Some(target) = at.ok().and_then(|i| rendered.link_at(i).cloned()) {
                host.update(cx, |this, cx| {
                    this.follow_reference(target, e.modifiers.shift, window, cx)
                });
                return;
            }
            if e.modifiers.shift {
                host.update(cx, |this, cx| {
                    this.open_reference(spot.page.clone(), spot.block.clone(), true, window, cx)
                });
                return;
            }
            let (Ok(i) | Err(i)) = at;
            let caret = (prefix + rendered.source_offset(i)).min(source_len);
            host.update(cx, |this, cx| {
                this.edit_reference(spot.clone(), caret, window, cx)
            });
        })
        .into_any_element()
}

fn bullet(selector: String, th: &Theme) -> Div {
    div()
        .debug_selector(move || selector)
        .w(px(14.))
        .text_color(th.bullet)
        .child("•")
}

/// A reference row. `prefix` + `ix` name the block's body for `debug_selector` (tests read
/// its bounds) and the row itself as `{prefix}-row-{ix}`; `pad_x` is the row's inset from
/// the panel edge, so the two call sites can keep their own measure without a second
/// renderer.
#[allow(clippy::too_many_arguments)]
pub fn reference_row<H: RefRowHost + 'static>(
    prefix: &'static str,
    ix: usize,
    row: RefRow<'_>,
    theme: &Theme,
    store: &Store,
    // Normalized titles of the page being read (DESIGN.md §3.7): its own name is bold ink.
    self_titles: &[String],
    pad_x: f32,
    host: Entity<H>,
) -> AnyElement {
    let th = theme.clone();
    let hit = row.hit;
    let (page, block) = (hit.page.clone(), hit.block.clone());
    let RefRow {
        children,
        hidden,
        editing,
        ..
    } = row;
    let (edit_child, mut editor) = match editing {
        Some(InPlace { child, editor }) => (child, Some(editor)),
        None => (None, None),
    };
    let edited = editor.is_some();
    let spot = |block: &BlockId| Line {
        host: host.clone(),
        spot: RefSpot {
            ix,
            page: page.clone(),
            hit: hit.block.clone(),
            block: block.clone(),
        },
    };

    // LR-3 with DESIGN.md §3.7: the ancestors above the block, each clickable. The group
    // header right above already names the page, so the path starts at the first ancestor
    // (parts are numbered from 1; the page was part 0). A block that sits directly on its
    // page gets no path line.
    let mut path = div()
        .debug_selector(|| format!("hit-path-{ix}"))
        .flex()
        .flex_wrap()
        .items_center()
        .gap_1()
        .text_size(px(CAPTION_SIZE))
        .line_height(px(crate::theme::SMALL_TIGHT.line))
        .text_color(th.muted);
    if !hit.breadcrumb.is_empty() {
        for (i, (ancestor, caption)) in hit.breadcrumb.iter().enumerate() {
            let label = path_label(caption);
            let label = if label.is_empty() {
                "(empty)".to_string()
            } else {
                label
            };
            let target = page.clone();
            let ancestor = ancestor.clone();
            let part_host = host.clone();
            if i > 0 {
                path = path.child(div().child("›"));
            }
            path = path.child(
                div()
                    .id(("path-part", ix * 100 + i))
                    .debug_selector(|| format!("hit-path-part-{ix}-{}", i + 1))
                    .cursor_pointer()
                    .hover(|s| s.text_color(th.link))
                    .child(label)
                    .on_mouse_down(MouseButton::Left, move |e, window, cx| {
                        cx.stop_propagation();
                        part_host.update(cx, |this, cx| {
                            this.open_reference_page(
                                target.clone(),
                                Some(ancestor.clone()),
                                e.modifiers.shift,
                                window,
                                cx,
                            )
                        });
                    }),
            );
        }
    }

    let main_body = body(
        &hit.text,
        hit.kind,
        format!("{prefix}-{}-{ix}", kind_name(hit.kind)),
        &hit.block,
        &th,
        store,
        self_titles,
    );
    let (row_host, body_host) = (host.clone(), host.clone());

    // LR-4: the first children inline, then a chip that opens the rest. Each child is its
    // own shaped text, so it gets its own hit-testing: a link inside it is followed, and a
    // click on anything else edits it or, on its bullet, opens it.
    let mut kids = div().flex().flex_col();
    for (i, child) in children.iter().enumerate() {
        let child_body = body(
            &child.text,
            child.kind,
            format!("hit-child-{}-{ix}-{i}", kind_name(child.kind)),
            &child.block,
            &th,
            store,
            self_titles,
        );
        let child_host = host.clone();
        let (open_page, open_block) = (page.clone(), child.block.clone());
        let child_editor = editor.take_if(|_| edit_child == Some(i));
        kids = kids.child(
            div()
                .debug_selector(|| format!("hit-child-{ix}-{i}"))
                .flex()
                .ml(px(14.))
                .pl_1()
                .border_l_1()
                .border_color(th.line)
                .child(bullet(format!("hit-child-bullet-{ix}-{i}"), &th))
                .children(to_do_box(
                    child.kind,
                    child.checked,
                    format!("{prefix}-child-todo-{ix}-{i}"),
                    &th,
                    Tick {
                        host: host.clone(),
                        page: page.clone(),
                        block: child.block.clone(),
                    },
                ))
                .child(text_cell(
                    div()
                        .flex_1()
                        .min_w_0()
                        .debug_selector(|| format!("hit-child-text-{ix}-{i}")),
                    child.kind,
                    child.checked,
                    child_body,
                    child_editor,
                    format!("hit-child-ring-{ix}-{i}"),
                    &th,
                    spot(&child.block),
                ))
                .on_mouse_down(MouseButton::Left, move |e, window, cx| {
                    cx.stop_propagation();
                    child_host.update(cx, |this, cx| {
                        this.open_reference(
                            open_page.clone(),
                            open_block.clone(),
                            e.modifiers.shift,
                            window,
                            cx,
                        )
                    });
                }),
        );
    }
    let more = (hidden > 0).then(|| {
        let block = block.clone();
        div()
            .id(("hit-more", ix))
            .debug_selector(|| format!("hit-more-{ix}-{hidden}"))
            .ml(px(28.))
            .px_2()
            .rounded(px(crate::theme::RADIUS_CONTROL))
            .text_size(px(CAPTION_SIZE))
            .text_color(th.link)
            .cursor_pointer()
            .hover(|s| s.bg(th.hover))
            .child(format!("+{hidden} more"))
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                // The chip is inside the hit row, whose click opens the block.
                cx.stop_propagation();
                body_host.update(cx, |this, cx| {
                    this.expand_reference_children(&block, window, cx)
                });
            })
    });
    let main_editor = editor.take_if(|_| edit_child.is_none());

    div()
        .id(("reference", ix))
        .debug_selector(move || format!("{prefix}-row-{ix}"))
        // DESIGN.md §2.2/§3.7: a referenced block is one step below body text.
        .text_size(px(REFERENCE.size))
        .line_height(px(REFERENCE.line))
        .px(px(pad_x))
        .py_0p5()
        .rounded(px(crate::theme::RADIUS_CHIP))
        .flex()
        .flex_col()
        .cursor_pointer()
        .when(!edited, |d| d.hover(|d| d.bg(th.hover)))
        .when(!hit.breadcrumb.is_empty(), |d| d.child(path))
        .child(
            div()
                .flex()
                .child(bullet(format!("{prefix}-bullet-{ix}"), &th))
                .children(to_do_box(
                    hit.kind,
                    hit.checked,
                    format!("{prefix}-todo-{ix}"),
                    &th,
                    Tick {
                        host: host.clone(),
                        page: page.clone(),
                        block: block.clone(),
                    },
                ))
                // A flex item's minimum width is its unwrapped text unless `min_w_0`, so
                // the body would run wide instead of wrapping at the panel's edge.
                .child(text_cell(
                    div()
                        .flex_1()
                        .min_w_0()
                        .debug_selector(|| format!("{prefix}-{ix}")),
                    hit.kind,
                    hit.checked,
                    main_body,
                    main_editor,
                    format!("{prefix}-ring-{ix}"),
                    &th,
                    spot(&hit.block),
                )),
        )
        .when(!children.is_empty(), |d| d.child(kids))
        .children(more)
        .on_mouse_down(MouseButton::Left, move |e, window, cx| {
            row_host.update(cx, |this, cx| {
                this.open_reference(page.clone(), block.clone(), e.modifiers.shift, window, cx)
            });
        })
        .into_any_element()
}

/// The most characters one part of a reference path shows (DESIGN.md §3.7).
const PATH_PART_CHARS: usize = 40;

/// One part of a reference path: the caption, or, when it is longer than
/// [`PATH_PART_CHARS`], its words up to that length and "…" (DESIGN.md §3.7: never cut in
/// the middle of a word without one).
fn path_label(caption: &str) -> String {
    if caption.chars().count() <= PATH_PART_CHARS {
        return caption.to_string();
    }
    let head: String = caption.chars().take(PATH_PART_CHARS).collect();
    let cut = head
        .trim_end()
        .rfind(char::is_whitespace)
        .unwrap_or(head.len());
    format!("{}…", head[..cut].trim_end())
}

#[cfg(test)]
mod tests {
    use super::path_label;

    /// DESIGN.md §3.7: a long path part ends at a whole word with "…"; a short one is kept.
    #[test]
    fn a_long_path_part_ends_at_a_word_with_an_ellipsis() {
        assert_eq!(path_label("Notes for tomorrow"), "Notes for tomorrow");
        assert_eq!(
            path_label("Sketched the outline of the beta announcement for the testers"),
            "Sketched the outline of the beta…"
        );
        let word = "x".repeat(50);
        assert_eq!(path_label(&word), format!("{}…", "x".repeat(40)));
    }
}
