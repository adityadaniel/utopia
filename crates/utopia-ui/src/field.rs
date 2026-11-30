//! Text field core shared by the block editor and single-line inputs (§13.5): a source
//! buffer with selection and IME marked range, grapheme-aware movement, UTF-16 mapping
//! for the platform input handler, and an element that shapes wrapped text through
//! GPUI's `StyledText` and paints selection and caret on top.

use std::ops::Range;

use gpui::{
    fill, point, px, size, App, Bounds, ContentMask, Element, ElementId, ElementInputHandler,
    Entity, EntityInputHandler, FocusHandle, FontId, GlobalElementId, GlyphId, Hsla,
    InspectorElementId, IntoElement, LayoutId, PaintQuad, Pixels, Point, StyledText, TextLayout,
    Window,
};
use utopia_core::text as t;

use crate::theme::{theme, Theme, VIM_CURSOR_MIN_WIDTH};

mod caret_motion;
use caret_motion::{CaretMotion, Target as CaretTarget};
mod cursor_blink;
use cursor_blink::CursorBlink;
pub use cursor_blink::{Fade, Wake};

/// Where to put the caret once the next layout is known (Up/Down between blocks keeps
/// the horizontal position, §13.5). The x is in window coordinates, so a block at another
/// indent depth takes the caret at the same place on screen, not at the same distance
/// from its own left edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Goal {
    FirstLine(Pixels),
    LastLine(Pixels),
}

/// Whether the platform input method owns a run of the buffer (§13.5).
///
/// While `Active` the text holds provisional glyphs the store has never seen, reported
/// back to the platform as the marked range, and the input method addresses them by
/// offset until it commits or unmarks them. Nothing else may persist, end the block or
/// edit the buffer meanwhile: clearing the range behind the IME's back leaves it
/// composing into offsets that no longer exist — the state a bare `Option<Range>` could
/// not name, and could be put into by any caller that touched the field.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Composition {
    #[default]
    None,
    Active {
        range: Range<usize>,
    },
}

impl Composition {
    pub fn range(&self) -> Option<&Range<usize>> {
        match self {
            Composition::None => None,
            Composition::Active { range } => Some(range),
        }
    }

    pub fn is_active(&self) -> bool {
        matches!(self, Composition::Active { .. })
    }
}

#[derive(Default)]
pub struct TextField {
    pub text: String,
    pub sel: Range<usize>,
    pub reversed: bool,
    pub composition: Composition,
    /// The buffer before the current or most recent composition began, so a host can
    /// tell a commit from a cancellation after [`Self::end_composition`] (§13.5).
    composition_base: Option<String>,
    pub multiline: bool,
    pub selecting: bool,
    pub goal: Option<Goal>,
    layout: Option<TextLayout>,
    layout_text: String,
    bounds: Option<Bounds<Pixels>>,
    caret_motion: Option<CaretMotion>,
    cursor_blink: CursorBlink,
    cursor_cell: Option<CursorCell>,
}

impl TextField {
    pub fn new(multiline: bool) -> Self {
        Self {
            multiline,
            ..Default::default()
        }
    }

    pub fn restart_cursor_blink(&mut self) {
        self.cursor_blink.restart();
    }

    pub fn clear_cursor_blink(&mut self) {
        self.cursor_blink.clear();
        self.cursor_cell = None;
    }

    pub fn block_cursor_fade(&self) -> Option<Fade> {
        self.cursor_blink.painted()
    }

    pub fn block_cursor_cell(&self) -> Option<CursorCell> {
        self.cursor_cell
    }

    /// The marked range, as the platform input method last reported it.
    pub fn marked(&self) -> Option<&Range<usize>> {
        self.composition.range()
    }

    /// True while the input method composes: the buffer is provisional and the input
    /// method, not the host, owns every edit to it.
    pub fn composing(&self) -> bool {
        self.composition.is_active()
    }

    /// The input method inserted `range` of provisional glyphs (`setMarkedText:`).
    /// Call before the glyphs land in the buffer, so [`Self::composition_base`] is the
    /// text they replaced.
    pub fn begin_composition(&mut self, range: Range<usize>) {
        self.reset_caret_motion();
        if !self.composition.is_active() {
            self.composition_base = Some(self.text.clone());
        }
        self.composition = Composition::Active { range };
    }

    /// The buffer as it was when the current or most recent composition started.
    pub fn composition_base(&self) -> Option<&str> {
        self.composition_base.as_deref()
    }

    /// The input method let go of its text: it committed (`replace_text_in_range`) or
    /// unmarked it. Returns whether it was composing.
    pub fn end_composition(&mut self) -> bool {
        std::mem::replace(&mut self.composition, Composition::None).is_active()
    }

    /// Replace the whole buffer with stored text. Only legal when the input method is not
    /// composing (callers check [`TextField::composing`] first, §13.5).
    pub fn set_text(&mut self, text: &str, caret: usize) {
        self.end_composition();
        self.reset_caret_motion();
        self.text = text.to_string();
        let c = t::floor_char_boundary(&self.text, caret);
        self.sel = c..c;
        self.reversed = false;
    }

    pub fn cursor(&self) -> usize {
        if self.reversed {
            self.sel.start
        } else {
            self.sel.end
        }
    }

    pub fn move_to(&mut self, o: usize) {
        let o = t::floor_char_boundary(&self.text, o);
        self.sel = o..o;
        self.reversed = false;
    }

    pub fn select_to(&mut self, o: usize) {
        self.reset_caret_motion();
        let o = t::floor_char_boundary(&self.text, o);
        if self.reversed {
            self.sel.start = o;
        } else {
            self.sel.end = o;
        }
        if self.sel.end < self.sel.start {
            self.reversed = !self.reversed;
            self.sel = self.sel.end..self.sel.start;
        }
    }

    pub fn selected_text(&self) -> &str {
        &self.text[self.sel.clone()]
    }

    /// Replace `range` with `new`; caret lands after the insertion. Ends a composition:
    /// this is the path the input method commits its text through (§13.5).
    pub fn replace(&mut self, range: Range<usize>, new: &str) {
        self.end_composition();
        let start = t::floor_char_boundary(&self.text, range.start);
        let end = t::floor_char_boundary(&self.text, range.end.max(start));
        self.text.replace_range(start..end, new);
        let c = start + new.len();
        self.sel = c..c;
        self.reversed = false;
    }

    pub fn prev_boundary(&self) -> usize {
        t::prev_grapheme(&self.text, self.cursor())
    }

    pub fn next_boundary(&self) -> usize {
        t::next_grapheme(&self.text, self.cursor())
    }

    pub fn line_start(&self) -> usize {
        self.text[..self.cursor()].rfind('\n').map_or(0, |i| i + 1)
    }

    pub fn line_end(&self) -> usize {
        let c = self.cursor();
        self.text[c..].find('\n').map_or(self.text.len(), |i| c + i)
    }

    /// The wrapped line the caret sits on: what macOS means by "line" in Cmd+Left,
    /// Cmd+Shift+Right and Cmd+Delete. A paragraph (the text between newlines) may wrap
    /// into several of these. The end of a soft-wrapped line is where the next one starts,
    /// so selecting to it takes the space the line broke at, as TextEdit does.
    ///
    /// Until the field has been laid out (nothing painted yet) nothing has wrapped, so the
    /// paragraph answers.
    pub fn visual_line(&self) -> Range<usize> {
        self.visual_line_at(self.cursor())
    }

    /// [`Self::visual_line`] for the line `ix` is drawn on.
    pub fn visual_line_at(&self, ix: usize) -> Range<usize> {
        let ix = t::floor_char_boundary(&self.text, ix.min(self.text.len()));
        let para_start = self.text[..ix].rfind('\n').map_or(0, |i| i + 1);
        let para_end = self.text[ix..]
            .find('\n')
            .map_or(self.text.len(), |i| ix + i);
        let para = para_start..para_end;
        let Some(y) = self.point_for(ix).map(|p| p.y) else {
            return para;
        };
        // Probe char boundaries only, so a probe never lands inside `日` or an emoji.
        let bounds: Vec<usize> = self.text[para.clone()]
            .char_indices()
            .map(|(i, _)| para.start + i)
            .chain([para.end])
            .collect();
        let row = |b: usize| self.point_for(b).map_or(y, |p| p.y);
        let start = bounds[bounds.partition_point(|&b| row(b) < y)];
        let end = bounds
            .get(bounds.partition_point(|&b| row(b) <= y))
            .copied()
            .unwrap_or(para.end);
        start..end
    }

    /// Whether [`Self::visual_line`] reflects the wraps on screen: true once the current
    /// text has been laid out, or before anything was laid out (nothing has wrapped). False
    /// between an edit and the next paint, when the old layout no longer applies and the
    /// paragraph fallback could be several lines longer than the line the user sees.
    pub fn wraps_known(&self) -> bool {
        self.layout.is_none() || self.layout().is_some()
    }

    /// Where Cmd+Right puts the caret: the end of the wrapped line. On a soft-wrapped line
    /// that is before the last character (usually the space it broke at), because the
    /// offset where the next line starts is drawn on the next line.
    pub fn visual_line_end_caret(&self) -> usize {
        let line = self.visual_line();
        if line.end < self.line_end() {
            t::prev_grapheme(&self.text, line.end).max(line.start)
        } else {
            line.end
        }
    }

    // ------------------------------------------------------------ UTF-16 mapping

    pub fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8 = 0;
        let mut utf16 = 0;
        for ch in self.text.chars() {
            if utf16 >= offset {
                break;
            }
            utf16 += ch.len_utf16();
            utf8 += ch.len_utf8();
        }
        utf8
    }

    pub fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16 = 0;
        let mut utf8 = 0;
        for ch in self.text.chars() {
            if utf8 >= offset {
                break;
            }
            utf8 += ch.len_utf8();
            utf16 += ch.len_utf16();
        }
        utf16
    }

    pub fn range_to_utf16(&self, r: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(r.start)..self.offset_to_utf16(r.end)
    }

    pub fn range_from_utf16(&self, r: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(r.start)..self.offset_from_utf16(r.end)
    }

    // ------------------------------------------------------------ layout queries

    fn layout(&self) -> Option<&TextLayout> {
        // Only trust a layout shaped from the current text.
        self.layout
            .as_ref()
            .filter(|_| self.layout_text == self.text)
    }

    pub fn has_layout(&self) -> bool {
        self.layout().is_some()
    }

    pub fn point_for(&self, ix: usize) -> Option<Point<Pixels>> {
        self.layout()?.position_for_index(ix.min(self.text.len()))
    }

    pub fn line_height(&self) -> Pixels {
        self.layout()
            .map_or(px(crate::theme::LINE_HEIGHT), |l| l.line_height())
    }

    pub fn index_at(&self, p: Point<Pixels>) -> usize {
        let Some(l) = self.layout() else {
            return self.text.len();
        };
        let ix = match l.index_for_position(p) {
            Ok(i) | Err(i) => i,
        };
        t::floor_char_boundary(&self.text, ix)
    }

    /// The caret offset nearest `p` on its visual line. [`Self::index_at`] takes the glyph
    /// that holds `p`, so an x that sits on the edge between two letters can fall into the
    /// one on the left; Up/Down would then lose a column at every step.
    pub fn nearest_index_at(&self, p: Point<Pixels>) -> usize {
        let ix = self.index_at(p);
        let next = t::next_grapheme(&self.text, ix);
        let (Some(a), Some(b)) = (self.point_for(ix), self.point_for(next)) else {
            return ix;
        };
        if next > ix && (a.y - b.y).abs() < px(1.) && (b.x - p.x).abs() < (p.x - a.x).abs() {
            next
        } else {
            ix
        }
    }

    /// The window x of the caret: what Up/Down aims for. No column is remembered between
    /// moves, so each step starts from where the caret is now.
    pub fn caret_window_x(&self) -> Option<Pixels> {
        Some(self.point_for(self.cursor())?.x)
    }

    /// Caret index one visual line up/down, under the caret's own x, or `None` at the
    /// first/last line.
    pub fn vertical(&self, up: bool) -> Option<usize> {
        let p = self.point_for(self.cursor())?;
        let lh = self.line_height();
        let first = self.point_for(0)?;
        let last = self.point_for(self.text.len())?;
        if (up && p.y <= first.y) || (!up && p.y >= last.y) {
            return None;
        }
        let y = if up { p.y - lh / 2. } else { p.y + lh * 1.5 };
        Some(self.nearest_index_at(point(p.x, y)))
    }

    pub fn on_first_line(&self) -> bool {
        match (self.point_for(self.cursor()), self.point_for(0)) {
            (Some(p), Some(f)) => p.y <= f.y,
            _ => true,
        }
    }

    pub fn on_last_line(&self) -> bool {
        match (
            self.point_for(self.cursor()),
            self.point_for(self.text.len()),
        ) {
            (Some(p), Some(l)) => p.y >= l.y,
            _ => true,
        }
    }

    /// IME candidate window placement.
    pub fn bounds_for_range(&self, r: Range<usize>) -> Option<Bounds<Pixels>> {
        let a = self.point_for(r.start)?;
        let b = self.point_for(r.end)?;
        let lh = self.line_height();
        Some(Bounds::from_corners(a, point(b.x.max(a.x), b.y + lh)))
    }

    pub(crate) fn reset_caret_motion(&mut self) {
        self.caret_motion = None;
    }

    fn resolve_goal(&mut self) {
        let (Some(goal), Some(b)) = (self.goal, self.bounds) else {
            return;
        };
        if !self.has_layout() {
            return;
        }
        self.goal = None;
        let lh = self.line_height();
        let ix = match goal {
            Goal::FirstLine(x) => self.nearest_index_at(point(x, b.top() + lh / 2.)),
            Goal::LastLine(x) => self.nearest_index_at(point(x, b.bottom() - lh / 2.)),
        };
        self.move_to(ix);
    }
}

/// Implemented by entities that own a [`TextField`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaretShape {
    Bar,
    Block,
}

pub trait FieldHost: EntityInputHandler + 'static {
    fn field(&self) -> &TextField;
    fn field_mut(&mut self) -> &mut TextField;
    fn focus_handle_ref(&self) -> &FocusHandle;
    /// Smooth movement is a block editor preference. Controls like search stay immediate.
    fn smooth_caret(&self, _cx: &App) -> bool {
        false
    }

    /// Whether the caret is drawn this frame. A host that blinks it (see [`Blink`])
    /// answers from its blink state; the default is a steady caret.
    fn caret_visible(&self) -> bool {
        true
    }

    fn accepts_marked_text(&self, _cx: &App) -> bool {
        true
    }

    fn caret_shape(&self, _cx: &App) -> CaretShape {
        CaretShape::Bar
    }

    fn clamp_cursor(&mut self, _cx: &App) {}
}

/// How long the caret stays in one state while blinking, and how long it holds steady
/// after a keystroke before blinking resumes.
pub const BLINK_INTERVAL: std::time::Duration = std::time::Duration::from_millis(500);

/// The caret's blink, kept the way Zed's `BlinkManager` keeps it. The state is plain so a
/// host owns the timers: every method returns the epoch the host should wake up with, and
/// a wake-up whose epoch is stale (a later pause or tick moved it on) does nothing, which
/// is how a keystroke cancels the blink that was due without tracking tasks.
///
/// Disabled, the caret is steady: a host that never enables it draws as before.
#[derive(Debug)]
pub struct Blink {
    epoch: usize,
    visible: bool,
    paused: bool,
    enabled: bool,
}

impl Default for Blink {
    fn default() -> Self {
        Self {
            epoch: 0,
            visible: true,
            paused: false,
            enabled: false,
        }
    }
}

impl Blink {
    pub fn visible(&self) -> bool {
        self.visible
    }

    /// Start blinking. Returns the epoch to [`Self::tick`] with at once, so the caret is
    /// shown in the frame being drawn and the first hide is scheduled; `None` when it was
    /// already running.
    pub fn enable(&mut self) -> Option<usize> {
        if self.enabled {
            return None;
        }
        self.enabled = true;
        self.paused = false;
        self.visible = false;
        Some(self.epoch)
    }

    /// Stop blinking and leave the caret steady for whoever draws it next.
    pub fn disable(&mut self) {
        self.enabled = false;
        self.visible = true;
    }

    /// A blink is due. When `epoch` is still current the caret flips and the next tick's
    /// epoch is returned, to be delivered after [`BLINK_INTERVAL`].
    pub fn tick(&mut self, epoch: usize) -> Option<usize> {
        if epoch != self.epoch || !self.enabled || self.paused {
            return None;
        }
        self.visible = !self.visible;
        self.epoch += 1;
        Some(self.epoch)
    }

    /// The caret moved or the text changed: show it steady and hold the blink. Returns
    /// the epoch to [`Self::resume`] with after [`BLINK_INTERVAL`].
    pub fn pause(&mut self) -> Option<usize> {
        if !self.enabled {
            return None;
        }
        self.visible = true;
        self.paused = true;
        self.epoch += 1;
        Some(self.epoch)
    }

    /// The hold after a pause is over: blink again unless something moved since.
    pub fn resume(&mut self, epoch: usize) -> Option<usize> {
        if epoch != self.epoch {
            return None;
        }
        self.paused = false;
        self.tick(epoch)
    }
}

/// For hosts that take typed text as it comes (see [`impl_field_input_handler`]).
pub fn no_intercept<T>(
    _: &mut T,
    _: Range<usize>,
    _: &str,
    _: &mut Window,
    _: &mut gpui::Context<T>,
) -> bool {
    false
}

/// Implements `EntityInputHandler` for a [`FieldHost`] by delegating to its field and
/// calling `$after(self, window, cx)` after every committed edit.
///
/// `$intercept(self, range, text, window, cx)` sees committed typing first (never IME
/// composition, which arrives through `replace_and_mark_text_in_range`) and returns
/// `true` when it applied the edit itself.
#[macro_export]
macro_rules! impl_field_input_handler {
    ($ty:ty, $after:path) => {
        $crate::impl_field_input_handler!($ty, $after, $crate::field::no_intercept);
    };
    ($ty:ty, $after:path, $intercept:path) => {
        impl gpui::EntityInputHandler for $ty {
            fn text_for_range(
                &mut self,
                range_utf16: std::ops::Range<usize>,
                actual_range: &mut Option<std::ops::Range<usize>>,
                _window: &mut gpui::Window,
                _cx: &mut gpui::Context<Self>,
            ) -> Option<String> {
                let f = $crate::field::FieldHost::field(self);
                let range = f.range_from_utf16(&range_utf16);
                let range = range.start.min(f.text.len())..range.end.min(f.text.len());
                actual_range.replace(f.range_to_utf16(&range));
                f.text.get(range).map(str::to_string)
            }

            fn selected_text_range(
                &mut self,
                _ignore_disabled_input: bool,
                _window: &mut gpui::Window,
                _cx: &mut gpui::Context<Self>,
            ) -> Option<gpui::UTF16Selection> {
                let f = $crate::field::FieldHost::field(self);
                Some(gpui::UTF16Selection {
                    range: f.range_to_utf16(&f.sel),
                    reversed: f.reversed,
                })
            }

            fn marked_text_range(
                &self,
                _window: &mut gpui::Window,
                _cx: &mut gpui::Context<Self>,
            ) -> Option<std::ops::Range<usize>> {
                let f = $crate::field::FieldHost::field(self);
                f.marked().map(|r| f.range_to_utf16(r))
            }

            fn unmark_text(&mut self, window: &mut gpui::Window, cx: &mut gpui::Context<Self>) {
                $crate::field::FieldHost::field_mut(self).end_composition();
                $after(self, window, cx);
            }

            fn replace_text_in_range(
                &mut self,
                range_utf16: Option<std::ops::Range<usize>>,
                new_text: &str,
                window: &mut gpui::Window,
                cx: &mut gpui::Context<Self>,
            ) {
                let f = $crate::field::FieldHost::field_mut(self);
                let range = range_utf16
                    .as_ref()
                    .map(|r| f.range_from_utf16(r))
                    .or_else(|| f.marked().cloned())
                    .unwrap_or(f.sel.clone());
                let text = if f.multiline {
                    new_text.to_string()
                } else {
                    new_text.replace('\n', " ")
                };
                if !$intercept(self, range.clone(), &text, window, cx) {
                    $crate::field::FieldHost::field_mut(self).replace(range, &text);
                    $after(self, window, cx);
                }
                cx.notify();
            }

            fn replace_and_mark_text_in_range(
                &mut self,
                range_utf16: Option<std::ops::Range<usize>>,
                new_text: &str,
                new_selected_range_utf16: Option<std::ops::Range<usize>>,
                window: &mut gpui::Window,
                cx: &mut gpui::Context<Self>,
            ) {
                if !$crate::field::FieldHost::accepts_marked_text(self, cx) {
                    return;
                }
                let f = $crate::field::FieldHost::field_mut(self);
                let range = range_utf16
                    .as_ref()
                    .map(|r| f.range_from_utf16(r))
                    .or_else(|| f.marked().cloned())
                    .unwrap_or(f.sel.clone());
                let start = range.start.min(f.text.len());
                let end = range.end.min(f.text.len()).max(start);
                let composing = !new_text.is_empty();
                if composing {
                    // Before the provisional glyphs land: this is the text a cancelled
                    // composition returns to.
                    f.begin_composition(start..start + new_text.len());
                }
                f.text.replace_range(start..end, new_text);
                if !composing {
                    // The input method emptied its text: the buffer is ours again.
                    f.end_composition();
                }
                let sel = new_selected_range_utf16
                    .as_ref()
                    .map(|r| {
                        // The selection is relative to the inserted text.
                        let inserted = &f.text[start..start + new_text.len()];
                        let to8 = |u: usize| {
                            let mut u8i = 0;
                            let mut u16i = 0;
                            for ch in inserted.chars() {
                                if u16i >= u {
                                    break;
                                }
                                u16i += ch.len_utf16();
                                u8i += ch.len_utf8();
                            }
                            start + u8i
                        };
                        to8(r.start)..to8(r.end)
                    })
                    .unwrap_or(start + new_text.len()..start + new_text.len());
                f.sel = sel;
                f.reversed = false;
                // Composition is provisional: nothing is persisted until it commits.
                cx.notify();
                if !composing {
                    $after(self, window, cx);
                }
            }

            fn bounds_for_range(
                &mut self,
                range_utf16: std::ops::Range<usize>,
                _bounds: gpui::Bounds<gpui::Pixels>,
                _window: &mut gpui::Window,
                _cx: &mut gpui::Context<Self>,
            ) -> Option<gpui::Bounds<gpui::Pixels>> {
                let f = $crate::field::FieldHost::field(self);
                f.bounds_for_range(f.range_from_utf16(&range_utf16))
            }

            fn character_index_for_point(
                &mut self,
                point: gpui::Point<gpui::Pixels>,
                _window: &mut gpui::Window,
                _cx: &mut gpui::Context<Self>,
            ) -> Option<usize> {
                let f = $crate::field::FieldHost::field(self);
                let ix = f.index_at(point);
                Some(f.offset_to_utf16(ix))
            }
        }
    };
}

/// Paints a [`TextField`]: wrapped text via `StyledText`, plus selection and caret.
pub struct FieldElement<V: FieldHost> {
    view: Entity<V>,
    text: StyledText,
    shown: String,
}

impl<V: FieldHost> FieldElement<V> {
    /// `shown` must be the exact string inside `text` (the buffer or a placeholder).
    pub fn new(view: Entity<V>, text: StyledText, shown: String) -> Self {
        Self { view, text, shown }
    }
}

pub struct Paint {
    selection: Vec<PaintQuad>,
    block: Option<BlockCell>,
    cursor: Option<PaintQuad>,
}

struct BlockCell {
    quad: PaintQuad,
    glyphs: Vec<CellGlyph>,
    glyph_color: Hsla,
    cell: CursorCell,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellInk {
    Redrawn,
    Emoji,
    Fallback,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CursorCell {
    pub bounds: Bounds<Pixels>,
    pub ink: CellInk,
}

struct CellGlyph {
    origin: Point<Pixels>,
    font: FontId,
    id: GlyphId,
    size: Pixels,
}

enum CellGlyphs {
    Redraw(Vec<CellGlyph>),
    Emoji,
    Unshaped,
}

fn cell_glyphs(
    layout: &TextLayout,
    text: &str,
    cell: Range<usize>,
    at: Point<Pixels>,
    line_height: Pixels,
) -> CellGlyphs {
    let line_start = text[..cell.start].rfind('\n').map_or(0, |i| i + 1);
    let Some(wrapped) = layout.line_layout_for_index(cell.start) else {
        return CellGlyphs::Unshaped;
    };
    let line = &wrapped.unwrapped_layout;
    let (start, end) = (cell.start - line_start, cell.end - line_start);
    let mine: Vec<_> = line
        .runs
        .iter()
        .flat_map(|r| r.glyphs.iter().map(|g| (r.font_id, g)))
        .filter(|(_, g)| g.index >= start && g.index < end)
        .collect();
    let Some(first) = mine.first().filter(|(_, g)| g.index == start) else {
        return CellGlyphs::Unshaped;
    };
    if mine.iter().any(|(_, g)| g.is_emoji) {
        return CellGlyphs::Emoji;
    }
    let baseline = at.y + (line_height - line.ascent - line.descent) / 2. + line.ascent;
    let x0 = first.1.position.x;
    CellGlyphs::Redraw(
        mine.iter()
            .map(|(font, g)| CellGlyph {
                origin: point(at.x + g.position.x - x0, baseline),
                font: *font,
                id: g.id,
                size: line.font_size,
            })
            .collect(),
    )
}

fn starts_wrapped_row(layout: &TextLayout, text: &str, ix: usize) -> bool {
    let line_start = text[..ix].rfind('\n').map_or(0, |i| i + 1);
    let Some(wrapped) = layout.line_layout_for_index(ix) else {
        return false;
    };
    let runs = &wrapped.unwrapped_layout.runs;
    wrapped.wrap_boundaries.iter().any(|b| {
        runs.get(b.run_ix)
            .and_then(|r| r.glyphs.get(b.glyph_ix))
            .is_some_and(|g| g.index == ix - line_start)
    })
}

fn row_continues(layout: &TextLayout, shown: &str, ix: usize, next: usize) -> bool {
    next > ix
        && next < shown.len()
        && !shown[ix..next].contains('\n')
        && !shown[next..].starts_with('\n')
        && !starts_wrapped_row(layout, shown, next)
}

fn cell_width(advance: Pixels, row_continues: bool) -> (Pixels, bool) {
    let min = px(VIM_CURSOR_MIN_WIDTH);
    match (row_continues, advance > px(0.)) {
        (true, true) => (advance, false),
        (true, false) => (min, true),
        (false, _) => (advance.max(min), false),
    }
}

struct CellSpec<'a> {
    at: Point<Pixels>,
    ix: usize,
    opacity: f32,
    shown: &'a str,
    layout: &'a TextLayout,
}

fn block_cursor(spec: CellSpec, line_height: Pixels, th: &Theme) -> BlockCell {
    let CellSpec {
        at,
        ix,
        opacity,
        shown,
        layout,
    } = spec;
    let pos = |i: usize| layout.position_for_index(i.min(shown.len()));
    let ix = ix.min(shown.len());
    let next = t::next_grapheme(shown, ix);
    let settled = pos(ix) == Some(at);
    let at = if settled && starts_wrapped_row(layout, shown, ix) {
        point(layout.bounds().left(), at.y + line_height)
    } else {
        at
    };
    let end = (next > ix).then(|| pos(next)).flatten();
    let advance = match end {
        Some(e) if (e.y - at.y).abs() < px(1.) => (e.x - at.x).max(px(0.)),
        _ => px(0.),
    };
    let (width, no_cell) = cell_width(advance, row_continues(layout, shown, ix, next));
    let bounds = Bounds::new(at, size(width, line_height));
    let blank = shown[ix..next].chars().all(char::is_whitespace);
    let glyphs = if !settled || no_cell {
        CellGlyphs::Unshaped
    } else if blank {
        CellGlyphs::Redraw(Vec::new())
    } else {
        cell_glyphs(layout, shown, ix..next, at, line_height)
    };
    let (ink, fill_color, glyphs) = match glyphs {
        CellGlyphs::Redraw(glyphs) => (CellInk::Redrawn, th.link, glyphs),
        CellGlyphs::Emoji => (CellInk::Emoji, th.link, Vec::new()),
        CellGlyphs::Unshaped => (CellInk::Fallback, th.selection, Vec::new()),
    };
    BlockCell {
        quad: fill(bounds, fill_color.opacity(opacity)),
        glyphs,
        glyph_color: th.paper.opacity(opacity),
        cell: CursorCell { bounds, ink },
    }
}

struct CellFrame {
    live: bool,
    focused: bool,
    line_height: Pixels,
}

fn block_cell<V: FieldHost>(
    view: &Entity<V>,
    spec: CellSpec,
    frame: CellFrame,
    window: &mut Window,
    cx: &mut App,
) -> BlockCell {
    let now = cx.background_executor().now();
    let th = theme(cx).clone();
    view.update(cx, |v, cx| {
        let fade = v
            .field_mut()
            .cursor_blink
            .sample(now, frame.live, || crate::motion::reduce_motion(cx));
        match fade.wake {
            Wake::NextFrame => window.request_animation_frame(),
            Wake::After(wait) => {
                let at = now + wait;
                if v.field_mut().cursor_blink.arm(at) {
                    cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(wait).await;
                        this.update(cx, |v, cx| {
                            if v.field_mut().cursor_blink.ring(at) {
                                cx.notify();
                            }
                        })
                        .ok();
                    })
                    .detach();
                }
            }
            Wake::Never => {}
        }
        let cell = block_cursor(
            CellSpec {
                opacity: fade.opacity,
                ..spec
            },
            frame.line_height,
            &th,
        );
        v.field_mut().cursor_cell = Some(cell.cell).filter(|_| frame.focused);
        cell
    })
}

impl<V: FieldHost> IntoElement for FieldElement<V> {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl<V: FieldHost> Element for FieldElement<V> {
    type RequestLayoutState = ();
    type PrepaintState = Paint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        Element::request_layout(&mut self.text, id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Paint {
        Element::prepaint(&mut self.text, id, inspector_id, bounds, state, window, cx);
        let layout = self.text.layout().clone();
        // Hand the field this frame's layout before the caret is placed: a goal left by
        // Up/Down from the next block resolves now, so the caret is never drawn for one
        // frame at the start or end of the block before it jumps to its column.
        let shown = self.shown.clone();
        let layout_now = layout.clone();
        let lh = layout.line_height();
        let caret = self.view.update(cx, |v, cx| {
            let smooth = v.smooth_caret(cx) && v.focus_handle_ref().is_focused(window);
            let (resolved, had_goal) = {
                let f = v.field_mut();
                f.layout = Some(layout_now);
                f.layout_text = shown;
                f.bounds = Some(bounds);
                let had_goal = f.goal.is_some();
                f.resolve_goal();
                (had_goal && f.goal.is_none(), had_goal)
            };
            if resolved {
                v.clamp_cursor(cx);
            }
            if had_goal && resolved {
                cx.notify();
            }
            let f = v.field_mut();

            let ix = if f.layout_text == f.text {
                f.cursor().min(f.text.len())
            } else {
                0
            };
            let caret = f
                .sel
                .is_empty()
                .then(|| layout.position_for_index(ix))
                .flatten();
            if let Some(laid_out) = caret.filter(|_| smooth && !f.composing() && !f.selecting) {
                // Relative to the field, so the animation follows the text when it scrolls.
                let target = CaretTarget {
                    position: laid_out - bounds.origin,
                    cursor: ix,
                    line_height: lh,
                    width: bounds.size.width,
                };
                let motion = f
                    .caret_motion
                    .get_or_insert_with(|| CaretMotion::new(target));
                let (position, moving) =
                    motion.update(target, cx.background_executor().now(), || {
                        crate::motion::reduce_motion(cx)
                    });
                if !moving {
                    return Some(laid_out);
                }
                window.request_animation_frame();
                Some(position + bounds.origin)
            } else {
                f.reset_caret_motion();
                caret
            }
        });
        let host = self.view.read(cx);
        let focused = host.focus_handle_ref().is_focused(window);
        let block_at = caret.filter(|_| host.caret_shape(cx) == CaretShape::Block);
        let block = match block_at {
            Some(at) => {
                let row = Bounds::new(point(bounds.left(), at.y), size(bounds.size.width, lh * 2.));
                let visible = window.content_mask().bounds.intersects(&row);
                let frame = CellFrame {
                    live: focused && visible && window.is_window_active(),
                    focused,
                    line_height: lh,
                };
                let real = self.shown == host.field().text;
                let spec = CellSpec {
                    at,
                    ix: if real { host.field().cursor() } else { 0 },
                    opacity: 1.,
                    shown: &self.shown,
                    layout: &layout,
                };
                Some(block_cell(&self.view, spec, frame, window, cx))
            }
            None => {
                let f = host.field();
                if f.cursor_cell.is_some() || f.cursor_blink.painted().is_some() {
                    self.view
                        .update(cx, |v, _| v.field_mut().clear_cursor_blink());
                }
                None
            }
        };
        let th = theme(cx).clone();
        let f = self.view.read(cx).field();
        let real = self.shown == f.text;
        let pos = |ix: usize| -> Option<Point<Pixels>> {
            if real {
                layout.position_for_index(ix.min(f.text.len()))
            } else {
                layout.position_for_index(0)
            }
        };
        let mut selection = Vec::new();
        if real && !f.sel.is_empty() {
            if let (Some(a), Some(b)) = (pos(f.sel.start), pos(f.sel.end)) {
                if (a.y - b.y).abs() < px(1.) {
                    selection.push(fill(
                        Bounds::from_corners(a, point(b.x, b.y + lh)),
                        th.selection,
                    ));
                } else {
                    selection.push(fill(
                        Bounds::from_corners(a, point(bounds.right(), a.y + lh)),
                        th.selection,
                    ));
                    if b.y > a.y + lh {
                        selection.push(fill(
                            Bounds::from_corners(
                                point(bounds.left(), a.y + lh),
                                point(bounds.right(), b.y),
                            ),
                            th.selection,
                        ));
                    }
                    selection.push(fill(
                        Bounds::from_corners(point(bounds.left(), b.y), point(b.x, b.y + lh)),
                        th.selection,
                    ));
                }
            }
        }
        let shape = self.view.read(cx).caret_shape(cx);
        let cursor = match shape {
            CaretShape::Bar => caret.map(|p| fill(Bounds::new(p, size(px(2.), lh)), th.link)),
            CaretShape::Block => None,
        };
        Paint {
            selection,
            block,
            cursor,
        }
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut (),
        prepaint: &mut Paint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.view.read(cx).focus_handle_ref().clone();
        window.handle_input(
            &focus,
            ElementInputHandler::new(bounds, self.view.clone()),
            cx,
        );
        let focused = focus.is_focused(window);
        for q in prepaint.selection.drain(..) {
            window.paint_quad(q);
        }
        let block = prepaint.block.take().filter(|_| focused);
        let (under, over) = match block {
            Some(b) if b.cell.ink == CellInk::Redrawn => (None, Some(b)),
            b => (b, None),
        };
        if let Some(cell) = under {
            window.paint_quad(cell.quad);
        }
        Element::paint(
            &mut self.text,
            id,
            inspector_id,
            bounds,
            state,
            &mut (),
            window,
            cx,
        );
        if let Some(b) = over {
            window.paint_quad(b.quad);
            let mask = ContentMask {
                bounds: b.cell.bounds,
            };
            window.with_content_mask(Some(mask), |window| {
                for g in b.glyphs {
                    window
                        .paint_glyph(g.origin, g.font, g.id, g.size, b.glyph_color)
                        .ok();
                }
            });
        }
        if focused && self.view.read(cx).caret_visible() {
            if let Some(c) = prepaint.cursor.take() {
                window.paint_quad(c);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_and_replace() {
        let mut f = TextField::new(true);
        f.set_text("hello world", 5);
        f.select_to(0);
        assert_eq!(f.selected_text(), "hello");
        assert!(f.reversed);
        f.replace(f.sel.clone(), "bye");
        assert_eq!(f.text, "bye world");
        assert_eq!(f.cursor(), 3);
    }

    #[test]
    fn a_cell_followed_on_its_row_is_exactly_its_grapheme_advance() {
        let min = px(VIM_CURSOR_MIN_WIDTH);
        assert_eq!(
            cell_width(px(4.2), true),
            (px(4.2), false),
            "an i before an l"
        );
        assert_eq!(cell_width(px(4.4), true), (px(4.4), false), "a word space");
        assert_eq!(cell_width(px(9.6), true), (px(9.6), false), "a wide letter");
        assert_eq!(
            cell_width(px(0.), true),
            (min, true),
            "no advance but a neighbour: the minimum, drawn as the under-text fallback"
        );
        assert_eq!(
            cell_width(px(0.), false),
            (min, false),
            "a line break, the end"
        );
        assert_eq!(
            cell_width(px(4.4), false),
            (min, false),
            "the space that ends a wrapped row"
        );
    }

    #[test]
    fn utf16_round_trip() {
        let mut f = TextField::new(false);
        f.set_text("a🎉b日", 0);
        for (u8i, u16i) in [(0, 0), (1, 1), (5, 3), (6, 4), (9, 5)] {
            assert_eq!(f.offset_to_utf16(u8i), u16i);
            assert_eq!(f.offset_from_utf16(u16i), u8i);
        }
    }

    #[test]
    fn line_bounds() {
        let mut f = TextField::new(true);
        f.set_text("one\ntwo\nthree", 6);
        assert_eq!(f.line_start(), 4);
        assert_eq!(f.line_end(), 7);
    }

    /// Without a laid-out frame the visual line is the paragraph: nothing has wrapped.
    #[test]
    fn visual_line_falls_back_to_the_newline_delimited_line() {
        let mut f = TextField::new(true);
        f.set_text("one\ntwo three", 6);
        assert_eq!(f.visual_line(), 4..13);
        assert_eq!(f.visual_line_end_caret(), 13);
        f.move_to(1);
        assert_eq!(f.visual_line(), 0..3);
    }

    /// §13.5: whether the input method owns the buffer is one explicit mode, entered and
    /// left only by the transitions that mean it, and reported to the platform as the
    /// marked range in UTF-16.
    #[test]
    fn composition_is_an_explicit_mode() {
        let mut f = TextField::new(true);
        f.set_text("abにほ", 8);
        assert!(!f.composing());
        assert_eq!(f.marked(), None);
        f.begin_composition(2..8);
        assert!(f.composing());
        assert_eq!(f.marked().cloned(), Some(2..8));
        assert_eq!(f.range_to_utf16(f.marked().unwrap()), 2..4);
        // The input method commits through `replace`: one transition out.
        f.replace(2..8, "にほ");
        assert!(!f.composing());
        assert_eq!(f.text, "abにほ");
        // A host replacing the whole buffer ends it too (only callers that have checked
        // `composing` may, §13.5).
        f.begin_composition(2..8);
        f.set_text("ab", 2);
        assert!(!f.composing());
        assert_eq!(f.text, "ab");
    }

    /// The caret blinks while enabled, shows steady for one interval after a keystroke
    /// (a pause), and a wake-up carrying a stale epoch does nothing, which is how a
    /// keystroke cancels the blink that was due without tracking tasks.
    #[test]
    fn the_caret_blinks_and_holds_steady_after_a_move() {
        let mut b = Blink::default();
        assert!(b.visible(), "a host that never blinks draws a steady caret");
        let e = b.enable().unwrap();
        assert!(!b.visible());
        let e = b.tick(e).unwrap();
        assert!(b.visible(), "the first tick shows the caret");
        let stale = e;
        let e = b.tick(e).unwrap();
        assert!(!b.visible(), "the next hides it");
        assert_eq!(b.tick(stale), None, "a stale epoch does nothing");
        let p = b.pause().unwrap();
        assert!(b.visible(), "a keystroke shows the caret at once");
        assert_eq!(b.tick(e), None, "the blink that was due is cancelled");
        let e = b.resume(p).unwrap();
        assert!(!b.visible(), "blinking resumes after the hold");
        assert_eq!(b.enable(), None, "already running");
        b.disable();
        assert!(b.visible(), "steady again once the edit ends");
        assert_eq!(b.tick(e), None);
        assert!(b.enable().is_some());
    }
}
