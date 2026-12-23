//! Design tokens, from DESIGN.md §2. Light and dark define the **same** token names
//! (§2.1); there is no third palette and nothing below this module may name a colour, a
//! type size, a radius or a layout dimension of its own.
//!
//! The colour tokens are exactly DESIGN.md §2.1's table, light and dark, from `paper` to
//! `pdf_selection`; a call site may not invent a colour (§2's "don't hardcode values
//! outside this list").
//! [`tests`] checks every text/background pair the spec implies at 4.5:1, and that the
//! two non-text greys are never promoted to text.
//!
//! Type (§2.2) is a set of [`TypeRole`]s: size, line height and weight travel together,
//! so a call site cannot pair a 36 px title with a 28 px line box. gpui 0.2.2 has no
//! letter-spacing, and macOS glyph rendering is antialiased by the platform text system,
//! so those two parts of §2.2 are not expressible here (DESIGN.md §7).
//!
//! Spatial tokens (§2.3, §2.4) are exported as `f32` points: the [spacing
//! scale](SPACING), the radii, and the content column, sidebar and top bar dimensions.

use gpui::{
    div, prelude::*, px, rgb, transparent_black, App, Div, ElementId, FontWeight, Global, Hsla,
    SharedString, Stateful, WindowAppearance,
};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::icons::{icon, Icon, ICON_SIZE};

/// A type role (DESIGN.md §2.2): everything a call site may say about type at once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeRole {
    pub size: f32,
    pub line: f32,
    pub weight: FontWeight,
}

impl TypeRole {
    /// Apply the role to a `Div`. Most call sites set `text_size` and `line_height` by
    /// hand (the line box often comes from the density setting), so this is a shortcut
    /// for the places that draw a role exactly as written.
    pub fn apply(self, d: Div) -> Div {
        d.text_size(px(self.size))
            .line_height(px(self.line))
            .font_weight(self.weight)
    }
}

const SANS: FontWeight = FontWeight::NORMAL;
const SANS_MEDIUM: FontWeight = FontWeight::MEDIUM;
const SANS_SEMIBOLD: FontWeight = FontWeight::SEMIBOLD;

/// The page title on a page view: 36 / 44, semibold (DESIGN.md §2.2).
pub const PAGE_TITLE: TypeRole = TypeRole {
    size: 36.,
    line: 44.,
    weight: SANS_SEMIBOLD,
};
/// A day's title in the Daily Notes feed: 30 / 38, semibold (§2.2, §3.5).
pub const DAY_TITLE: TypeRole = TypeRole {
    size: 30.,
    line: 38.,
    weight: SANS_SEMIBOLD,
};
/// A section heading (and the top outline heading): 20 / 28, semibold (§2.2).
pub const SECTION: TypeRole = TypeRole {
    size: 20.,
    line: 28.,
    weight: SANS_SEMIBOLD,
};
/// The title of a folded (empty) day row: 17 / 26, semibold (§2.2, §3.6).
pub const EMPTY_DAY_TITLE: TypeRole = TypeRole {
    size: 17.,
    line: 26.,
    weight: SANS_SEMIBOLD,
};
/// Block text in the outline: 16 / 28, regular (§2.2, §3.1).
pub const BODY: TypeRole = TypeRole {
    size: 16.,
    line: 28.,
    weight: SANS,
};
/// Text of a block shown inside the Linked References panel: 14 / 26, regular (§2.2, §3.7).
pub const REFERENCE: TypeRole = TypeRole {
    size: 14.,
    line: 26.,
    weight: SANS,
};
/// Nav, buttons and search: 14 / 22, regular or medium (§2.2).
pub const UI: TypeRole = TypeRole {
    size: 14.,
    line: 22.,
    weight: SANS,
};
/// Meta, footer and property keys: 13 / 20, regular (§2.2).
pub const SMALL: TypeRole = TypeRole {
    size: 13.,
    line: 20.,
    weight: SANS,
};
/// The tighter of the two small sizes: 12 / 18 (§2.2).
pub const SMALL_TIGHT: TypeRole = TypeRole {
    size: 12.,
    line: 18.,
    weight: SANS,
};
/// A mono label ("PAGES", "TAGS", a property group): 12 / 16, uppercase (§2.2).
pub const LABEL: TypeRole = TypeRole {
    size: 12.,
    line: 16.,
    weight: SANS_MEDIUM,
};
/// The sidebar's mono label: 11 / 16 (§2.2).
pub const SIDEBAR_LABEL: TypeRole = TypeRole {
    size: 11.,
    line: 16.,
    weight: SANS_MEDIUM,
};
/// Counts, kbd and weekday labels: mono 12 (§2.2).
pub const COUNT: TypeRole = TypeRole {
    size: 12.,
    line: 16.,
    weight: SANS,
};
/// The workspace name in the sidebar row: 15 / 22, semibold (§3.2).
pub const WORKSPACE_NAME: TypeRole = TypeRole {
    size: 15.,
    line: 22.,
    weight: SANS_SEMIBOLD,
};
/// An inline tag chip's text: 14 px (§3.1).
pub const TAG: TypeRole = TypeRole {
    size: 14.,
    line: 22.,
    weight: SANS,
};
/// The "Today" pill: Mono 12 weight 500 on a 20 px line (§3.4).
pub const PILL: TypeRole = TypeRole {
    size: 12.,
    line: DAY_CAPTION_LINE,
    weight: SANS_MEDIUM,
};
/// A reference type label ("Scheduled for this day"): Mono 11, §3.1.
pub const REF_LABEL: TypeRole = TypeRole {
    size: 11.,
    line: 16.,
    weight: SANS_MEDIUM,
};

/// The spacing scale: every gap §2.3 allows, on a 4 px base.
pub const SPACING: [f32; 12] = [4., 8., 12., 16., 20., 24., 32., 40., 48., 56., 64., 96.];

/// The content column's widest line: 760 px, centred (§2.3).
pub const CONTENT_MAX_WIDTH: f32 = 760.;
/// Air above the content column (§2.3).
pub const CONTENT_PADDING_TOP: f32 = 32.;
/// Air above a page view, which carries a title (§2.3).
pub const CONTENT_PADDING_TOP_PAGE: f32 = 56.;
/// Air to the left and right of the content column (§2.3).
pub const CONTENT_PADDING_X: f32 = 36.;
/// Air below the last block (§2.3).
pub const CONTENT_PADDING_BOTTOM: f32 = 96.;
/// Space above a day section's 1 px `line_soft` divider in the feed (§2.3).
pub const DAY_GAP: f32 = 40.;
/// Space below that divider, before the day's header or its empty-day rows (§2.3).
pub const DAY_DIVIDER_BELOW: f32 = 24.;

// Stacked panes (§4.3).
/// A pane's width: 560 px (the spec allows 480 to 720).
pub const PANE_WIDTH: f32 = 560.;
/// The strip an older pane keeps when the next one slides over it, and where pane `i`
/// sticks (`i × 40`).
pub const PANE_SPINE: f32 = 40.;
/// A pane showing less than this becomes a spine.
pub const PANE_SPINE_THRESHOLD: f32 = 80.;
/// The pane header: 44 px, holding the close button.
pub const PANE_HEADER_HEIGHT: f32 = 44.;
/// Air below a pane's last block (§4.3: padding 0 40px 72px).
pub const PANE_PADDING_BOTTOM: f32 = 72.;
/// Where a spine's vertical title starts, from the top of the spine.
pub const SPINE_TITLE_TOP: f32 = 18.;
/// The ring around a link whose page is open in the next pane: 2 px of `link_tint`.
pub const LINK_RING_WIDTH: f32 = 2.;
/// That ring's radius (§4.3: 3).
pub const RADIUS_LINK_RING: f32 = 3.;
/// A page title inside a pane: 30 / 38, semibold (§4.3).
pub const PANE_PAGE_TITLE: TypeRole = TypeRole {
    size: 30.,
    line: 38.,
    weight: SANS_SEMIBOLD,
};
/// A day title inside a pane: 26 / 34, semibold (§4.3).
pub const PANE_DAY_TITLE: TypeRole = TypeRole {
    size: 26.,
    line: 34.,
    weight: SANS_SEMIBOLD,
};
/// A spine's title: 13 / 500 (§4.3), drawn one glyph per line.
pub const SPINE_TITLE: TypeRole = TypeRole {
    size: 13.,
    line: 16.,
    weight: SANS_MEDIUM,
};

/// The left sidebar: 280 px wide, never below 240, 18 px padding (§2.3).
pub const SIDEBAR_WIDTH: f32 = 280.;
pub const SIDEBAR_MIN_WIDTH: f32 = 240.;
pub const SIDEBAR_PADDING: f32 = 18.;

/// The top bar: at least 52 px tall, 8 px by 20 px padding (§2.3).
pub const TOP_BAR_MIN_HEIGHT: f32 = 52.;
pub const TOP_BAR_PADDING_Y: f32 = 8.;
pub const TOP_BAR_PADDING_X: f32 = 20.;

/// The title bar is transparent and the traffic lights sit on the app's own top row
/// (DESIGN.md §3.16). The close button's left edge lines up with the sidebar's content
/// (12 padding + 8 row padding); its top centres the 14 pt buttons on the 52 pt top band
/// that the top bar and the sidebar's workspace row share.
pub const TRAFFIC_LIGHT_X: f32 = 20.;
pub const TRAFFIC_LIGHT_Y: f32 = 19.;
/// The width the three buttons take on macOS 26 (14 pt each, 23 pt apart), plus 4 pt so
/// the row's 8 pt gap after them reads as 12.
pub const TRAFFIC_LIGHTS_WIDTH: f32 = 64.;

/// Radius 4: kbd, ref-type label, small chips, checkboxes (§2.4).
pub const RADIUS_CHIP: f32 = 4.;
/// Radius 5: tag chips (§2.4).
pub const RADIUS_TAG: f32 = 5.;
/// Radius 6: nav items, ghost buttons, property rows (§2.4).
pub const RADIUS_CONTROL: f32 = 6.;
/// Radius 8: inputs, search field, button groups (§2.4).
pub const RADIUS_INPUT: f32 = 8.;
/// Radius 10: panels such as Linked references (§2.4).
pub const RADIUS_PANEL: f32 = 10.;
/// Radius 13: the status pill and count badges, fully round (§2.4).
pub const RADIUS_PILL: f32 = 13.;

/// The line grid a block row follows: 28 px (§3.1).
pub const LINE_GRID: f32 = 28.;

// Controls (§3.4) and the sidebar/top bar frame (§3.2, §3.3).
/// A ghost icon button: 32 × 32, radius 6.
pub const GHOST_BUTTON: f32 = 32.;
/// Ghost text button height (§3.4: 28–32 px).
pub const GHOST_TEXT_HEIGHT: f32 = 28.;
/// Code card text size (§3.1).
pub const CODE_TEXT_SIZE: f32 = 13.;
/// The header date calendar's width.
pub const CALENDAR_PANEL_WIDTH: f32 = 200.;
/// The reference filter/sort menu width.
pub const REFS_MENU_WIDTH: f32 = 160.;
/// The source-page column above a reference hit.
pub const REF_TITLE_WIDTH: f32 = 160.;
/// The sidebar's sync popover width.
pub const SYNC_POPOVER_WIDTH: f32 = 232.;
/// A text button or the day-navigation group: 32 px tall.
pub const BUTTON_HEIGHT: f32 = 32.;
/// A ghost text button's side padding (§3.4: 0 8–10).
pub const BUTTON_PADDING_X: f32 = 10.;
/// A sidebar nav row: 34 px tall, radius 6.
pub const NAV_ROW_HEIGHT: f32 = 34.;
/// The sidebar search field: 36 px tall, radius 8.
pub const SEARCH_HEIGHT: f32 = 36.;
/// The workspace row's initial square: 24 px.
pub const WORKSPACE_SQUARE: f32 = 24.;
/// A page row in the sidebar: 32 px tall.
pub const PAGE_ROW_HEIGHT: f32 = 32.;
/// A mini-calendar day cell: 30 px tall.
pub const CALENDAR_CELL_HEIGHT: f32 = 30.;
/// The day-with-notes dot under a calendar date: 4 px.
pub const CALENDAR_DOT: f32 = 4.;
/// The footer's status dot: 8 px.
pub const FOOTER_DOT: f32 = 8.;
/// A collapsed "Unlinked references" row (DESIGN.md §3.7): at least 44 px tall.
pub const UNLINKED_ROW_HEIGHT: f32 = 44.;

// Properties bar (DESIGN.md §3.8).
/// The key column: 140 px on a page, narrower in a compact pane.
pub const PROPERTY_KEY_WIDTH: f32 = 140.;
pub const PROPERTY_KEY_WIDTH_COMPACT: f32 = 90.;
/// A property row is at least 36 px tall.
pub const PROPERTY_ROW_MIN_HEIGHT: f32 = 36.;
/// 6 px above and below the rows, behind the 1 px `line_soft` borders.
pub const PROPERTY_PADDING_Y: f32 = 6.;
/// 20 px between the page title and the bar.
pub const PROPERTY_GAP_BELOW_TITLE: f32 = 20.;
/// A hovered row reaches 8 px past the content on each side.
pub const PROPERTY_HOVER_BLEED: f32 = 8.;
/// A status value's pill (§3.8): 26 px tall, 10 px sides, fully round.
pub const STATUS_PILL_HEIGHT: f32 = 26.;
pub const STATUS_PILL_PADDING_X: f32 = 10.;
/// Its in-progress dot.
pub const STATUS_DOT: f32 = 7.;
/// A page-link value's avatar (§3.8): 22 px round, 10 px semibold initials.
pub const AVATAR_SIZE: f32 = 22.;
pub const AVATAR_TEXT: f32 = 10.;
/// The key column's property icon (§3.8: 15 px).
pub const PROPERTY_ICON: f32 = 15.;
pub const PROPERTY_ICON_HIT_PAD: f32 = 3.;
pub const PROPERTY_ICON_CHOICE: f32 = 28.;
pub const PROPERTY_ICON_MENU_COLUMNS: f32 = 7.;
pub const PROPERTY_ICON_CHOICE_GAP: f32 = 2.;
pub const PROPERTY_ICON_MENU_WIDTH: f32 = PROPERTY_ICON_MENU_COLUMNS * PROPERTY_ICON_CHOICE
    + (PROPERTY_ICON_MENU_COLUMNS - 1.) * PROPERTY_ICON_CHOICE_GAP
    + 2. * 4.
    + 2.;
/// The bar's "Add property" and alias input control height (§3.8).
pub const PROPERTY_CONTROL_HEIGHT: f32 = 28.;
/// The alias input's width while adding one (§3.8).
pub const PROPERTY_ALIAS_WIDTH: f32 = 160.;
/// 48 px between the page body and the Linked references panel (§4.2).
pub const PAGE_REFS_GAP: f32 = 48.;
/// A keyboard hint chip: 20 px tall, radius 4.
pub const KBD_HEIGHT: f32 = 20.;
/// The focus ring §3.4 asks for: 2 px, offset 2. gpui 0.2 has no outline, so controls draw
/// this themselves when they have a focus handle.
pub const FOCUS_RING: f32 = 2.;
pub const FOCUS_RING_OFFSET: f32 = 2.;
/// A "Today" pill or tag chip's side padding (§3.4).
pub const CHIP_PADDING_X: f32 = 7.;
/// A keyboard hint chip's side padding.
pub const KBD_PADDING_X: f32 = 6.;
/// The page actions menu's width (§3.3).
pub const PAGE_MENU_WIDTH: f32 = 190.;
/// The gap between a control and its floating menu.
pub const MENU_OFFSET: f32 = 6.;
/// The room a sidebar footer's vault name may take before it truncates (§3.2).
pub const VAULT_NAME_MAX_WIDTH: f32 = 120.;
/// The widest a button's label tooltip grows (§2.5's nearest thing to a label).
pub const TOOLTIP_MAX_WIDTH: f32 = 240.;

// Block row (§3.1). A row starts with a 20 px caret slot in the gutter outside the text
// column, then a 24 px bullet slot, then the content; children step right by the spec's
// 31 px margin + 13 px padding + 1 px thread line.
pub const CARET_SLOT: f32 = 20.;
pub const BULLET_SLOT: f32 = 24.;
pub const CHILD_INDENT: f32 = 45.;
/// The tighter step Settings → Appearance → Indent offers instead of [`CHILD_INDENT`].
pub const NARROW_INDENT: f32 = 26.;
const _: () = assert!(NARROW_INDENT < CHILD_INDENT);
/// Where a main-pane row starts, from the content column's edge: the caret slot and the
/// bullet slot's left margin hang in the column's side padding, so a top-level bullet's
/// left edge sits on the page title's left edge (§3.1) and its text starts
/// [`BLOCK_TEXT_LEFT`] in.
pub const ROW_GUTTER: f32 = CONTENT_PADDING_X - CARET_SLOT - (BULLET_SLOT - BULLET_SIZE) / 2.;
pub const BLOCK_TEXT_LEFT: f32 = ROW_GUTTER + CARET_SLOT + BULLET_SLOT;
const _: () = assert!(ROW_GUTTER >= 0.);
/// The step a compact pane (the 380 px right sidebar, a split) uses instead. §3.1's 45 px
/// is measured for the 760 px column; at depth 8 it would start the text past the edge of
/// a narrow pane, so a compact row keeps the previous, narrower step and its thread lines.
pub const COMPACT_INDENT: f32 = 22.;
const _: () = assert!(COMPACT_INDENT < CHILD_INDENT);
/// Where a thread line sits from the row it belongs to, under the parent bullet's centre.
pub const THREAD_OFFSET: f32 = 31.;
pub const BULLET_SIZE: f32 = 6.;
/// The ring around a collapsed block's bullet (§3.1).
pub const COLLAPSED_RING: f32 = 12.;
pub const EDIT_RING: f32 = 1.5;
/// The collapse chevron (§3.1).
pub const CARET_SIZE: f32 = 12.;
pub const VIM_CURSOR_MIN_WIDTH: f32 = 8.;
pub const VIM_CURSOR_FADE: std::time::Duration = std::time::Duration::from_millis(250);
pub const VIM_CURSOR_HIDDEN: std::time::Duration = std::time::Duration::from_millis(100);
pub const VIM_CURSOR_SOLID: std::time::Duration = std::time::Duration::from_millis(400);
pub const VIM_CURSOR_BLINKS: u32 = 15;
const SWITCH_WIDTH: f32 = 34.;
const SWITCH_HEIGHT: f32 = 20.;
const SWITCH_PADDING: f32 = 2.;
const SWITCH_THUMB: f32 = 16.;

/// A to-do's checkbox and the gap before its text (§3.1).
pub const TODO_SIZE: f32 = 16.;
pub const TODO_GAP: f32 = 4.;
/// The check drawn inside a done to-do.
pub const TODO_CHECK_SIZE: f32 = 11.;
/// An inline tag chip: height 18, 4 px sides, radius 5 (§3.1, §2.4).
pub const TAG_HEIGHT: f32 = 18.;
pub const TAG_PADDING_X: f32 = 4.;
/// A ref-type label: height 20, 7 px sides, radius 4 (§3.1).
pub const REF_TYPE_HEIGHT: f32 = 20.;
pub const REF_TYPE_PADDING_X: f32 = 7.;

// Day header and empty day rows (§3.5, §3.6).
/// The weekday line, tall enough for the Today pill.
pub const DAY_CAPTION_LINE: f32 = 20.;
/// The gap below a day title before its first block (§3.5).
pub const DAY_HEADER_GAP: f32 = 8.;
/// An empty day row is a click target, at least 44 px (§3.6).
pub const EMPTY_DAY_HEIGHT: f32 = 44.;
/// The weekday column of an empty day row, fixed so the dates line up (§3.6).
pub const EMPTY_DAY_WEEKDAY_WIDTH: f32 = 92.;
/// Empty day rows in one group sit 4 px apart (§3.6).
pub const EMPTY_DAY_GAP: f32 = 4.;
/// Every row hover reaches this far past the text on each side, radius 6 (§2.1, §3.6).
pub const ROW_HOVER_BLEED: f32 = 8.;

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    // ---- DESIGN.md §2.1 ---------------------------------------------------------------
    /// The main writing surface.
    pub paper: Hsla,
    /// The sidebar background, and a property row under the pointer.
    pub shelf: Hsla,
    /// The fill of a reference panel.
    pub well: Hsla,
    /// Ghost button hover, kbd background.
    pub hover: Hsla,
    /// An active sidebar item.
    pub selected: Hsla,
    /// A sidebar item under the pointer.
    pub nav_hover: Hsla,
    /// Borders, thread lines, the sidebar edge.
    pub line: Hsla,
    /// Dividers between days and sections, count badge background.
    pub line_soft: Hsla,
    /// Input, button and chip borders.
    pub line_strong: Hsla,
    /// Primary text.
    pub ink: Hsla,
    /// Nav text and reference text.
    pub ink_2: Hsla,
    /// Secondary text and icons.
    pub ink_3: Hsla,
    /// Labels, placeholders, counts.
    pub muted: Hsla,
    /// Bullets and carets only. Never text (§2.1).
    pub bullet: Hsla,
    /// Disabled icon strokes and the offline dot. Never text (§2.1).
    pub disabled: Hsla,
    /// Page links, date links, focus, today.
    pub link: Hsla,
    /// Link hover and pressed.
    pub link_hover: Hsla,
    /// The "Today" pill's fill (`link` at 10%, solid).
    pub link_tint: Hsla,
    /// Tag chip and avatar fill.
    pub tag_bg: Hsla,
    /// Tag chip text and avatar initials.
    pub tag_ink: Hsla,
    /// The "in progress" status dot; the only status colour so far.
    pub status_progress: Hsla,

    // ---- DESIGN.md §2.1, status, selection and overlay roles -----------------------------
    /// The text selection fill behind a highlighted range.
    pub selection: Hsla,
    /// Code block syntax roles (§3.11, `crate::syntax`): keywords, strings, numbers, and
    /// function and type names. Comments use `muted`. Each reaches 4.5:1 on `well` and
    /// `code_bg`.
    pub syntax_keyword: Hsla,
    pub syntax_string: Hsla,
    pub syntax_number: Hsla,
    pub syntax_name: Hsla,
    /// A code block's card fill.
    pub code_bg: Hsla,
    /// The sync banner's fill.
    pub banner_bg: Hsla,
    /// A search hit or a find-in-page highlight.
    pub highlight_bg: Hsla,
    pub danger_bg: Hsla,
    pub danger: Hsla,
    pub warning: Hsla,
    /// A healthy state that is not a link: the in-sync dot (SB-4).
    pub success: Hsla,
    /// The dimming layer under a modal palette.
    pub scrim: Hsla,
    /// PDF highlight overlays (independent of light/dark paper).
    pub pdf_highlight: Hsla,
    pub pdf_selection: Hsla,
    /// The sheet under a PDF page: white in both themes, as the document is.
    pub pdf_paper: Hsla,
}

impl Global for Theme {}

impl Theme {
    pub fn light() -> Self {
        Self {
            paper: rgb(0xffffff).into(),
            shelf: rgb(0xf6f6f4).into(),
            well: rgb(0xfafaf8).into(),
            hover: rgb(0xf1f1ee).into(),
            selected: rgb(0xe9e9e5).into(),
            nav_hover: rgb(0xededea).into(),
            line: rgb(0xe8e7e3).into(),
            line_soft: rgb(0xefeeea).into(),
            line_strong: rgb(0xe1e0db).into(),
            ink: rgb(0x1b1b19).into(),
            ink_2: rgb(0x3a3a35).into(),
            ink_3: rgb(0x57574f).into(),
            muted: rgb(0x6c6c65).into(),
            bullet: rgb(0x8a8a83).into(),
            disabled: rgb(0xb9b8b1).into(),
            link: rgb(0x2d5bd2).into(),
            link_hover: rgb(0x2249b0).into(),
            link_tint: rgb(0xeaeffb).into(),
            tag_bg: rgb(0xe9ecf4).into(),
            tag_ink: rgb(0x34415f).into(),
            status_progress: rgb(0xc27a12).into(),

            selection: rgb(0xb7d2fb).into(),
            code_bg: rgb(0xf0f0ee).into(),
            syntax_keyword: rgb(0x8a3a8f).into(),
            syntax_string: rgb(0x2f6b2f).into(),
            syntax_number: rgb(0xa04a12).into(),
            syntax_name: rgb(0x2a5ea8).into(),
            banner_bg: rgb(0xeaf2ff).into(),
            highlight_bg: rgb(0xfff1a8).into(),
            danger_bg: rgb(0xfbe4e4).into(),
            danger: rgb(0xb42318).into(),
            warning: rgb(0x9a5a00).into(),
            success: rgb(0x1f7a3d).into(),
            scrim: gpui::hsla(0., 0., 0., 0.18),
            pdf_highlight: gpui::hsla(0.14, 0.95, 0.55, 0.35),
            pdf_selection: gpui::hsla(0.6, 0.9, 0.55, 0.25),
            pdf_paper: rgb(0xffffff).into(),
        }
    }

    /// The dark palette (DESIGN.md §2.1: the same names, dark values, contrast-checked by
    /// [`tests::every_text_pair_reaches_contrast`]). Warm greys, so the paper still reads
    /// as paper at night.
    pub fn dark() -> Self {
        Self {
            paper: rgb(0x1b1b19).into(),
            shelf: rgb(0x151514).into(),
            well: rgb(0x202020).into(),
            hover: rgb(0x262624).into(),
            selected: rgb(0x2c2c29).into(),
            nav_hover: rgb(0x232322).into(),
            line: rgb(0x33332f).into(),
            line_soft: rgb(0x2a2a27).into(),
            line_strong: rgb(0x3d3d38).into(),
            ink: rgb(0xe9e8e3).into(),
            ink_2: rgb(0xc6c5be).into(),
            ink_3: rgb(0xa3a29a).into(),
            muted: rgb(0x8f8e86).into(),
            bullet: rgb(0x6e6d66).into(),
            disabled: rgb(0x55554f).into(),
            link: rgb(0x7fa3f0).into(),
            link_hover: rgb(0x9db9f5).into(),
            link_tint: rgb(0x262f45).into(),
            tag_bg: rgb(0x2a3040).into(),
            tag_ink: rgb(0xc3cee6).into(),
            status_progress: rgb(0xe0a445).into(),

            selection: rgb(0x264f8f).into(),
            code_bg: rgb(0x22221f).into(),
            syntax_keyword: rgb(0xd4a6e0).into(),
            syntax_string: rgb(0x9ccc8e).into(),
            syntax_number: rgb(0xe5ac7a).into(),
            syntax_name: rgb(0x8db6ee).into(),
            banner_bg: rgb(0x222e42).into(),
            highlight_bg: rgb(0x4e461f).into(),
            danger_bg: rgb(0x4a2222).into(),
            danger: rgb(0xff9c94).into(),
            warning: rgb(0xf0b45a).into(),
            success: rgb(0x6fd08c).into(),
            scrim: gpui::hsla(0., 0., 0., 0.42),
            pdf_highlight: gpui::hsla(0.14, 0.95, 0.55, 0.35),
            pdf_selection: gpui::hsla(0.6, 0.9, 0.55, 0.25),
            pdf_paper: rgb(0xffffff).into(),
        }
    }

    pub fn for_appearance(a: WindowAppearance) -> Self {
        match a {
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Self::dark(),
            _ => Self::light(),
        }
    }

    /// The theme a window should install. `UTOPIA_APPEARANCE=light|dark` pins it, which is
    /// how the verification shots capture both schemes on a machine set to one; otherwise
    /// the window follows the system appearance as before.
    pub fn for_window(window_appearance: WindowAppearance) -> Self {
        Self::for_pinned(
            std::env::var("UTOPIA_APPEARANCE").ok().as_deref(),
            window_appearance,
        )
    }

    fn for_pinned(pin: Option<&str>, window_appearance: WindowAppearance) -> Self {
        match pin {
            Some("dark") => Self::dark(),
            Some("light") => Self::light(),
            _ => Self::for_appearance(window_appearance),
        }
    }
}

pub fn theme(cx: &App) -> &Theme {
    cx.global::<Theme>()
}

/// A quiet control (DESIGN.md §3.4): 6 px radius, a 13 px `ink_3` label and a `hover`
/// background on hover. The transparent border keeps the hit box stable; no line appears,
/// because a ghost button has no border (the outline button does). Use [`quiet_menu`] when
/// a menu opens from it.
pub fn quiet_control(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    th: &Theme,
) -> Stateful<Div> {
    div()
        .id(id)
        .px_2()
        .py_0p5()
        .rounded(px(RADIUS_CONTROL))
        .border_1()
        .border_color(transparent_black())
        .text_size(px(SMALL.size))
        .text_color(th.ink_3)
        .cursor_pointer()
        .hover(|d| d.bg(th.hover).text_color(th.ink))
        .child(label.into())
}

pub(crate) fn page_menu_surface(id: &'static str, th: &Theme) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.into())
        .occlude()
        .w(px(PAGE_MENU_WIDTH))
        .p_1()
        .flex()
        .flex_col()
        .gap_0p5()
        .bg(th.well)
        .border_1()
        .border_color(th.line)
        .rounded(px(RADIUS_CONTROL))
}

pub(crate) fn menu_divider(th: &Theme) -> Div {
    div().h(px(1.)).my_1().bg(th.line)
}

/// A [`quiet_control`] inside a row that has its own `hover` fill (an empty day row,
/// DESIGN.md §3.4/§3.6): on the row's fill a `hover` hover would vanish, so it uses
/// `selected`, and the button still reads as its own target.
pub fn quiet_control_in_row(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    th: &Theme,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(GHOST_TEXT_HEIGHT))
        .flex()
        .items_center()
        .px_2()
        .rounded(px(RADIUS_CONTROL))
        .border_1()
        .border_color(transparent_black())
        .text_size(px(SMALL.size))
        .text_color(th.ink_3)
        .cursor_pointer()
        .hover(|d| d.bg(th.selected).text_color(th.ink))
        .child(label.into())
}

/// A destructive quiet control: "Delete page" in a menu, red at rest and on hover.
pub fn quiet_danger(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    th: &Theme,
) -> Stateful<Div> {
    div()
        .id(id)
        .px_2()
        .py_0p5()
        .rounded(px(RADIUS_CONTROL))
        .border_1()
        .border_color(transparent_black())
        .text_size(px(SMALL.size))
        .text_color(th.danger)
        .cursor_pointer()
        .hover(|d| {
            d.bg(th.danger_bg)
                .border_color(th.line)
                .text_color(th.danger)
        })
        .child(label.into())
}

/// A control that opens a menu; the chevron says so.
pub fn quiet_menu(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    th: &Theme,
) -> Stateful<Div> {
    let label: SharedString = label.into();
    quiet_control(id, format!("{label} ▾"), th)
}

/// A ghost icon button (DESIGN.md §3.4): 32 × 32, radius 6, transparent, `hover` under the
/// pointer. The icon is monochrome and takes the control's colour; gpui 0.2 has no
/// accessibility tree, so the caller names it for the scripted UI (`debug_selector`) and,
/// where it has one, a tooltip stands in for the missing label.
pub fn ghost_icon(id: impl Into<ElementId>, glyph: Icon, th: &Theme) -> Stateful<Div> {
    div()
        .id(id)
        .size(px(GHOST_BUTTON))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_CONTROL))
        .cursor_pointer()
        .hover(|d| d.bg(th.hover))
        .child(icon(glyph, ICON_SIZE, th.ink_3))
}

/// A ghost text button (§3.4): 32 px tall, 10 px sides, 13 px `ink_3`, `hover` under the
/// pointer. Use [`outline_button`] where the spec asks for a hairline.
pub fn ghost_text(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    th: &Theme,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(BUTTON_HEIGHT))
        .flex_none()
        .flex()
        .items_center()
        .px(px(BUTTON_PADDING_X))
        .rounded(px(RADIUS_CONTROL))
        .text_size(px(SMALL.size))
        .text_color(th.ink_3)
        .cursor_pointer()
        .hover(|d| d.bg(th.hover).text_color(th.ink))
        .child(label.into())
}

/// An outline button (§3.4): a ghost text button with a `line_strong` hairline and paper
/// fill.
pub fn outline_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    th: &Theme,
) -> Stateful<Div> {
    ghost_text(id, label, th)
        .bg(th.paper)
        .border_1()
        .border_color(th.line_strong)
}

/// A keyboard hint chip (§2.1 "kbd background", §3.4): mono 12 on `hover`, radius 4.
pub fn kbd(label: impl Into<SharedString>, th: &Theme) -> Div {
    div()
        .h(px(KBD_HEIGHT))
        .flex_none()
        .flex()
        .items_center()
        .px(px(KBD_PADDING_X))
        .rounded(px(RADIUS_CHIP))
        .bg(th.hover)
        .font_family(label_mono())
        .text_size(px(COUNT.size))
        .text_color(th.ink_3)
        .child(label.into())
}

/// A sidebar nav row (§3.2): 34 px tall, radius 6, 14 px. Active: `selected` fill, `ink`
/// at 500 with the icon in `link`; hover: `nav_hover`.
pub fn nav_row(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    glyph: Option<Icon>,
    active: bool,
    th: &Theme,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(NAV_ROW_HEIGHT))
        .flex()
        .items_center()
        .gap_2()
        .px_2()
        .rounded(px(RADIUS_CONTROL))
        .text_size(px(UI.size))
        .line_height(px(UI.line))
        .text_color(if active { th.ink } else { th.ink_2 })
        .when(active, |d| {
            d.bg(th.selected).font_weight(FontWeight::MEDIUM)
        })
        .cursor_pointer()
        // An active row keeps `selected` under the pointer (DESIGN.md §3.2).
        .when(!active, |d| d.hover(|d| d.bg(th.nav_hover)))
        .when_some(glyph, |d, glyph| {
            d.child(icon(
                glyph,
                ICON_SIZE,
                if active { th.link } else { th.ink_3 },
            ))
        })
        .child(div().flex_1().min_w_0().truncate().child(label.into()))
}

/// SF Mono, by the name CoreText gives the system's monospaced UI font. It ships with
/// macOS (`/System/Library/Fonts/SFNSMono.ttf`), so nothing is bundled for it.
pub const SF_MONO: &str = ".AppleSystemUIFontMonospaced";

/// The UI font in force, as its index in `UiFont::ALL` (DESIGN.md §2.2). Process-wide,
/// like the UI font itself: `appearance` sets it when the font is installed or changed, and
/// the helpers that draw a label (`kbd`, `count_chip`…) only take the `Theme`, so the mono
/// families are read here rather than from the `Appearance` global.
static MONO_PAIR: AtomicUsize = AtomicUsize::new(0);

/// Pair the mono families with `font`.
pub(crate) fn set_mono_pair(font: crate::appearance::UiFont) {
    let ix = crate::appearance::UiFont::ALL
        .iter()
        .position(|f| *f == font)
        .unwrap_or(0);
    MONO_PAIR.store(ix, Ordering::Relaxed);
}

fn mono_pair() -> crate::appearance::UiFont {
    crate::appearance::UiFont::ALL
        .get(MONO_PAIR.load(Ordering::Relaxed))
        .copied()
        .unwrap_or_default()
}

/// The monospace family for code that pairs with the UI font in force
/// ([`crate::appearance::UiFont::code_mono`]).
pub fn code_mono() -> &'static str {
    mono_pair().code_mono()
}

/// The mono family for labels, counts, shortcuts and weekday labels that pairs with the
/// UI font in force ([`crate::appearance::UiFont::label_mono`]).
pub fn label_mono() -> &'static str {
    mono_pair().label_mono()
}

/// The small count that follows a name (LR-2, DESIGN.md §3.4): mono 12 in `ink_3` on a
/// `line_soft` badge, fully round.
pub fn count_chip(count: usize, th: &Theme) -> Div {
    div()
        .flex_none()
        .font_family(label_mono())
        .text_size(px(COUNT.size))
        .text_color(th.ink_3)
        .bg(th.line_soft)
        .px_2()
        .py(px(1.))
        .rounded_full()
        .child(count.to_string())
}

/// The "Today" pill beside a day's weekday label (§3.4, §3.5): a fully round
/// `link_tint` chip in the link colour. The caller adds the id and, in the feed, the click
/// that scrolls back to today (§4.1).
pub fn today_pill(label: impl Into<SharedString>, th: &Theme) -> Div {
    div()
        .h(px(DAY_CAPTION_LINE))
        .flex()
        .items_center()
        .px(px(REF_TYPE_PADDING_X))
        .rounded_full()
        .bg(th.link_tint)
        .font_family(label_mono())
        .text_size(px(PILL.size))
        .font_weight(PILL.weight)
        .text_color(th.link)
        .child(label.into())
}

/// A reference type label ("Scheduled for this day", §3.1): a 20 px white chip with a
/// hairline and mono 11 text. It marks what kind of reference a group is.
pub fn ref_type_label(label: impl Into<SharedString>, th: &Theme) -> Div {
    div()
        .h(px(REF_TYPE_HEIGHT))
        .flex()
        .items_center()
        .px(px(REF_TYPE_PADDING_X))
        .rounded(px(RADIUS_CHIP))
        .border_1()
        .border_color(th.line_strong)
        .bg(th.paper)
        .font_family(label_mono())
        .text_size(px(REF_LABEL.size))
        .text_color(th.ink_3)
        .child(label.into())
}

/// A control's label size: the UI role's size (rows size their own line box).
pub const CONTROL_SIZE: f32 = UI.size;

/// The one type scale (DESIGN.md §2.2): page title down to caption. An outline heading
/// never draws larger than the page title. These are the scalar views of the roles above,
/// for call sites that already take their line height from the row (body) or the density.
pub const TITLE_SIZE: f32 = PAGE_TITLE.size;
pub const H1_SIZE: f32 = SECTION.size;
pub const H2_SIZE: f32 = 18.;
pub const H3_SIZE: f32 = 17.;
pub const BODY_SIZE: f32 = BODY.size;
pub const CAPTION_SIZE: f32 = SMALL_TIGHT.size;
/// The Body role's text and leading. An outline row takes its line box from `Density` in
/// [`crate::appearance`] instead (22, 24 or 26 px); this is the fallback before a layout.
pub const TEXT_SIZE: f32 = BODY.size;
pub const LINE_HEIGHT: f32 = BODY.line;
/// The UI caps visual indentation; deeper blocks show a depth badge (§6.1).
pub const MAX_VISUAL_DEPTH: usize = 12;

/// The point size and line box of an outline heading (PG-3). H1 is the section heading,
/// 20 / 28, and never passes the page title; H2 and H3 step down from it.
pub fn heading_metrics(level: u8) -> (f32, f32) {
    match level {
        1 => (SECTION.size, SECTION.line),
        2 => (H2_SIZE, 26.),
        _ => (H3_SIZE, 24.),
    }
}

/// A drawn switch (DESIGN.md §2.4: no image assets; every size is a token). A true control,
/// so the whole row is the target and the knob shows the state.
pub(crate) fn settings_switch(on: bool, th: &Theme) -> Div {
    div()
        .w(px(SWITCH_WIDTH))
        .h(px(SWITCH_HEIGHT))
        .flex_none()
        .rounded_full()
        .bg(if on { th.link } else { th.line_strong })
        .p(px(SWITCH_PADDING))
        .flex()
        .items_center()
        .when(on, |d| d.justify_end())
        .when(!on, |d| d.justify_start())
        .child(div().size(px(SWITCH_THUMB)).rounded_full().bg(th.paper))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::Rgba;

    /// DESIGN.md §2.2: the mono families pair with the UI font: SF Mono for labels and
    /// code with the system font; Plex Mono labels and Menlo code with IBM Plex Sans; Geist
    /// Mono for both with Geist.
    #[test]
    fn the_mono_families_follow_the_ui_font() {
        use crate::appearance::UiFont;
        // The pure pairing, not the process-wide value: tests run in parallel and other
        // tests install fonts too.
        let pairs: Vec<_> = UiFont::ALL
            .iter()
            .map(|f| (f.label_mono(), f.code_mono()))
            .collect();
        assert_eq!(
            pairs,
            [
                (SF_MONO, SF_MONO),
                (crate::fonts::IBM_PLEX_MONO, "Menlo"),
                (crate::fonts::GEIST_MONO, crate::fonts::GEIST_MONO),
            ]
        );
    }

    /// The verification shots need both schemes from a machine set to one: an environment
    /// pin decides the theme, and without it the window still follows the system.
    #[test]
    fn the_appearance_can_be_pinned_for_verification_shots() {
        assert_eq!(
            Theme::for_pinned(Some("dark"), WindowAppearance::Light),
            Theme::dark()
        );
        assert_eq!(
            Theme::for_pinned(Some("light"), WindowAppearance::Dark),
            Theme::light()
        );
        assert_eq!(
            Theme::for_pinned(None, WindowAppearance::Dark),
            Theme::dark()
        );
        assert_eq!(
            Theme::for_pinned(Some("sepia"), WindowAppearance::VibrantLight),
            Theme::light(),
            "an unknown value falls back to the system appearance"
        );
    }

    /// DESIGN.md §2.1: both palettes define every token under the same name, and the two
    /// are not the same colours with different names.
    #[test]
    fn every_token_is_named_in_both_palettes() {
        let l = Theme::light();
        let d = Theme::dark();
        let spec = [
            ("paper", l.paper, d.paper),
            ("shelf", l.shelf, d.shelf),
            ("well", l.well, d.well),
            ("hover", l.hover, d.hover),
            ("selected", l.selected, d.selected),
            ("nav_hover", l.nav_hover, d.nav_hover),
            ("line", l.line, d.line),
            ("line_soft", l.line_soft, d.line_soft),
            ("line_strong", l.line_strong, d.line_strong),
            ("ink", l.ink, d.ink),
            ("ink_2", l.ink_2, d.ink_2),
            ("ink_3", l.ink_3, d.ink_3),
            ("muted", l.muted, d.muted),
            ("bullet", l.bullet, d.bullet),
            ("disabled", l.disabled, d.disabled),
            ("link", l.link, d.link),
            ("link_hover", l.link_hover, d.link_hover),
            ("link_tint", l.link_tint, d.link_tint),
            ("tag_bg", l.tag_bg, d.tag_bg),
            ("tag_ink", l.tag_ink, d.tag_ink),
            ("status_progress", l.status_progress, d.status_progress),
            ("syntax_keyword", l.syntax_keyword, d.syntax_keyword),
            ("syntax_string", l.syntax_string, d.syntax_string),
            ("syntax_number", l.syntax_number, d.syntax_number),
            ("syntax_name", l.syntax_name, d.syntax_name),
        ];
        for (name, light, dark) in spec {
            assert_ne!(light, dark, "a dark theme has its own value for {name}");
        }
        assert_ne!(l.danger, l.link, "danger is not the link colour");
    }

    /// DESIGN.md §2.1's table, hex for hex: a typo in the light palette is a failing test,
    /// not a lighter sidebar. (`link_tint` is the spec's solid rendering of `link` at 10%.)
    #[test]
    fn the_light_palette_is_the_spec_table() {
        let th = Theme::light();
        let table = [
            ("paper", th.paper, 0xffffff),
            ("syntax_keyword", th.syntax_keyword, 0x8a3a8f),
            ("syntax_string", th.syntax_string, 0x2f6b2f),
            ("syntax_number", th.syntax_number, 0xa04a12),
            ("syntax_name", th.syntax_name, 0x2a5ea8),
            ("shelf", th.shelf, 0xf6f6f4),
            ("well", th.well, 0xfafaf8),
            ("hover", th.hover, 0xf1f1ee),
            ("selected", th.selected, 0xe9e9e5),
            ("nav_hover", th.nav_hover, 0xededea),
            ("line", th.line, 0xe8e7e3),
            ("line_soft", th.line_soft, 0xefeeea),
            ("line_strong", th.line_strong, 0xe1e0db),
            ("ink", th.ink, 0x1b1b19),
            ("ink_2", th.ink_2, 0x3a3a35),
            ("ink_3", th.ink_3, 0x57574f),
            ("muted", th.muted, 0x6c6c65),
            ("bullet", th.bullet, 0x8a8a83),
            ("disabled", th.disabled, 0xb9b8b1),
            ("link", th.link, 0x2d5bd2),
            ("link_hover", th.link_hover, 0x2249b0),
            ("link_tint", th.link_tint, 0xeaeffb),
            ("tag_bg", th.tag_bg, 0xe9ecf4),
            ("tag_ink", th.tag_ink, 0x34415f),
            ("status_progress", th.status_progress, 0xc27a12),
        ];
        for (name, colour, hex) in table {
            let rgba = Rgba::from(colour);
            let got = ((rgba.r * 255.).round() as u32) << 16
                | ((rgba.g * 255.).round() as u32) << 8
                | (rgba.b * 255.).round() as u32;
            let channel = |shift: u32| ((got >> shift) & 0xff) as i32;
            let want = |shift: u32| (hex >> shift) & 0xff;
            for shift in [16, 8, 0] {
                assert!(
                    (channel(shift) - want(shift)).abs() <= 1,
                    "{name} is {got:#08x}, the spec says {hex:#08x}"
                );
            }
        }
    }

    /// DESIGN.md §2.1: "Every text and background pair must reach at least 4.5:1". These
    /// are the pairs the spec defines and the app draws: readable text on the three
    /// surfaces, link and tag foregrounds on their own fills, and the foregrounds of the
    /// transient highlight surfaces. `status_progress` is a dot, not a text role.
    #[test]
    fn every_text_pair_reaches_contrast() {
        for (palette, th) in [("light", Theme::light()), ("dark", Theme::dark())] {
            let surfaces = [("paper", th.paper), ("shelf", th.shelf), ("well", th.well)];
            for (fg_name, fg) in [
                ("ink", th.ink),
                ("ink_2", th.ink_2),
                ("ink_3", th.ink_3),
                ("muted", th.muted),
                ("link", th.link),
                ("link_hover", th.link_hover),
            ] {
                for (bg_name, bg) in surfaces {
                    let ratio = contrast(fg, bg);
                    assert!(
                        ratio >= 4.5,
                        "{palette}: {fg_name} on {bg_name} is {ratio:.2}:1, below 4.5:1"
                    );
                }
            }
            // §3.11: code block syntax roles on both fills a code block can have.
            for (fg_name, fg) in [
                ("syntax_keyword", th.syntax_keyword),
                ("syntax_string", th.syntax_string),
                ("syntax_number", th.syntax_number),
                ("syntax_name", th.syntax_name),
                ("muted", th.muted),
            ] {
                for (bg_name, bg) in [("well", th.well), ("code_bg", th.code_bg)] {
                    let ratio = contrast(fg, bg);
                    assert!(
                        ratio >= 4.5,
                        "{palette}: {fg_name} on {bg_name} is {ratio:.2}:1, below 4.5:1"
                    );
                }
            }
            for (fg_name, fg, bg_name, bg) in [
                ("tag_ink", th.tag_ink, "tag_bg", th.tag_bg),
                ("link", th.link, "link_tint", th.link_tint),
                ("ink", th.ink, "hover", th.hover),
                ("ink", th.ink, "selected", th.selected),
                ("ink", th.ink, "nav_hover", th.nav_hover),
                // §3.2: sidebar counts sit on active and hovered rows.
                ("ink_3", th.ink_3, "selected", th.selected),
                ("ink_3", th.ink_3, "nav_hover", th.nav_hover),
                ("ink_3", th.ink_3, "hover", th.hover),
                // §3.4/§3.6: a quiet control and its row hover.
                ("ink_3", th.ink_3, "line_soft", th.line_soft),
                ("muted", th.muted, "hover", th.hover),
                ("muted", th.muted, "nav_hover", th.nav_hover),
                // §2.1 "On a fill": today's cell, a done checkbox, the workspace initial.
                ("paper", th.paper, "link", th.link),
                ("paper", th.paper, "ink", th.ink),
                // §2.1 "Selected": the second text on a chosen row, and a link in it.
                ("ink_2", th.ink_2, "selected", th.selected),
                ("link", th.link, "selected", th.selected),
                // Links inside a hovered row, a chip or a chosen option.
                ("link", th.link, "hover", th.hover),
                ("link", th.link, "nav_hover", th.nav_hover),
                ("link", th.link, "line_soft", th.line_soft),
                // §3.12, §3.13: marks and chips in block text.
                ("ink", th.ink, "line_soft", th.line_soft),
                ("ink", th.ink, "code_bg", th.code_bg),
                ("muted", th.muted, "code_bg", th.code_bg),
                ("ink", th.ink, "highlight_bg", th.highlight_bg),
                ("ink", th.ink, "selection", th.selection),
                // §3.17: banners and the flash of a row in Settings.
                ("ink", th.ink, "banner_bg", th.banner_bg),
                ("ink_3", th.ink_3, "banner_bg", th.banner_bg),
                ("warning", th.warning, "banner_bg", th.banner_bg),
                ("link", th.link, "banner_bg", th.banner_bg),
            ] {
                let ratio = contrast(fg, bg);
                assert!(
                    ratio >= 4.5,
                    "{palette}: {fg_name} on {bg_name} is {ratio:.2}:1, below 4.5:1"
                );
            }
            // §2.1 status roles the app sets text in.
            for (fg_name, fg) in [
                ("danger", th.danger),
                ("warning", th.warning),
                ("success", th.success),
            ] {
                for (bg_name, bg) in surfaces {
                    let ratio = contrast(fg, bg);
                    assert!(
                        ratio >= 4.5,
                        "{palette}: {fg_name} on {bg_name} is {ratio:.2}:1, below 4.5:1"
                    );
                }
            }
            let ratio = contrast(th.danger, th.danger_bg);
            assert!(
                ratio >= 4.5,
                "{palette}: danger on its own fill is {ratio:.2}:1"
            );
            for (name, c) in [("bullet", th.bullet), ("disabled", th.disabled)] {
                let ratio = contrast(c, th.paper);
                assert!(
                    ratio < 4.5,
                    "{palette}: {name} reaches {ratio:.2}:1 on paper; the spec reserves it for \
                     bullets and disabled strokes, never text"
                );
            }
        }
    }

    /// DESIGN.md §2.1 names three fills `muted` is kept off, because the pair is under
    /// 4.5:1 in at least one theme. If a palette change makes one pass in both, the rule
    /// is stale: take it out of the spec instead of leaving a trap nobody can explain.
    #[test]
    fn the_fills_muted_is_kept_off_still_fail() {
        let (l, d) = (Theme::light(), Theme::dark());
        for (name, light, dark) in [
            (
                "selected",
                contrast(l.muted, l.selected),
                contrast(d.muted, d.selected),
            ),
            (
                "line_soft",
                contrast(l.muted, l.line_soft),
                contrast(d.muted, d.line_soft),
            ),
            (
                "banner_bg",
                contrast(l.muted, l.banner_bg),
                contrast(d.muted, d.banner_bg),
            ),
        ] {
            assert!(
                light.min(dark) < 4.5,
                "muted on {name} passes in both themes ({light:.2}, {dark:.2}); DESIGN.md \
                 §2.1 still forbids it"
            );
        }
    }

    /// DESIGN.md §2.1: `bullet` and `disabled` are never text colours. The app draws them
    /// only as fills and strokes; a `text_color` call with either is a bug (carets and
    /// bullets are glyphs in `bullet`, which §3.1 allows, but not prose).
    #[test]
    fn bullet_and_disabled_are_never_text_colours() {
        for (path, src) in crate::sources::ui_sources() {
            for pattern in [
                ["text_color(th.", "disabled)"].concat(),
                ["text_color(theme.", "disabled)"].concat(),
            ] {
                assert!(
                    !src.contains(&pattern),
                    "{} uses {pattern}; disabled is a stroke colour, never text",
                    path.display()
                );
            }
            let lines: Vec<&str> = src.lines().collect();
            let bullet_colour = ["text_color(th.", "bullet)"].concat();
            for (i, line) in lines.iter().enumerate() {
                if line.contains(&bullet_colour) {
                    // The only allowed use is a bullet or caret glyph, never a sentence.
                    // The glyph is the child on the next line, hence the window.
                    let end = (i + 4).min(lines.len());
                    let window = &lines[i.saturating_sub(2)..end];
                    assert!(
                        window.iter().any(|l| l.contains("\"•\"")
                            || l.contains("\"▸\"")
                            || l.contains("\"▾\"")),
                        "{}:{}: bullet used as text: {}",
                        path.display(),
                        i + 1,
                        line.trim()
                    );
                }
            }
        }
    }

    /// DESIGN.md §2.4: "No shadows anywhere." And §2: no colour is named outside this
    /// module. Both are checked against the source, so a stray `.shadow_md()` or `rgb()`
    /// fails the build's tests, not a review.
    #[test]
    fn no_shadows_and_no_raw_colours_outside_the_theme() {
        for (path, src) in crate::sources::ui_sources() {
            if path.file_name().and_then(|n| n.to_str()) == Some("theme.rs") {
                continue;
            }
            for (i, line) in src.lines().enumerate() {
                assert!(
                    !line.contains(".shadow_"),
                    "{}:{}: DESIGN.md §2.4 forbids shadows: {}",
                    path.display(),
                    i + 1,
                    line.trim()
                );
                assert!(
                    !line.contains("rgb(0x") && !line.contains("hsla("),
                    "{}:{}: a colour outside theme.rs: {}",
                    path.display(),
                    i + 1,
                    line.trim()
                );
            }
        }
    }

    /// DESIGN.md §2.3: the spacing scale is exactly the allowed values, and the layout
    /// dimensions are the ones the spec states.
    #[test]
    fn spacing_scale_and_frame_match_the_spec() {
        assert_eq!(
            SPACING,
            [4., 8., 12., 16., 20., 24., 32., 40., 48., 56., 64., 96.]
        );
        assert_eq!((CONTENT_MAX_WIDTH, CONTENT_PADDING_X), (760., 36.));
        assert_eq!((CONTENT_PADDING_TOP, CONTENT_PADDING_TOP_PAGE), (32., 56.));
        assert_eq!((SIDEBAR_WIDTH, SIDEBAR_MIN_WIDTH), (280., 240.));
        assert_eq!(SIDEBAR_PADDING, 18.);
        const {
            assert!(
                SIDEBAR_PADDING <= TRAFFIC_LIGHT_X,
                "the workspace row starts the traffic lights' room at TRAFFIC_LIGHT_X (§3.18)"
            )
        };
        assert_eq!((TOP_BAR_MIN_HEIGHT, TOP_BAR_PADDING_Y), (52., 8.));
        for gap in [DAY_GAP, CONTENT_PADDING_TOP] {
            assert!(SPACING.contains(&gap), "{gap} is not on the 4 px scale");
        }
        assert_eq!(
            [
                RADIUS_CHIP,
                RADIUS_TAG,
                RADIUS_CONTROL,
                RADIUS_INPUT,
                RADIUS_PANEL,
                RADIUS_PILL,
            ],
            [4., 5., 6., 8., 10., 13.],
            "DESIGN.md §2.4"
        );
        assert_eq!(
            LINE_GRID, BODY.line,
            "a block row follows the 28 px line grid"
        );
    }

    /// DESIGN.md §2.2: the type roles are the sizes and line boxes in the table, and the
    /// scale descends.
    #[test]
    fn type_roles_match_the_spec() {
        assert_eq!((PAGE_TITLE.size, PAGE_TITLE.line), (36., 44.));
        assert_eq!((DAY_TITLE.size, DAY_TITLE.line), (30., 38.));
        assert_eq!((SECTION.size, SECTION.line), (20., 28.));
        assert_eq!((EMPTY_DAY_TITLE.size, EMPTY_DAY_TITLE.line), (17., 26.));
        assert_eq!((BODY.size, BODY.line), (16., 28.));
        assert_eq!((REFERENCE.size, REFERENCE.line), (14., 26.));
        assert_eq!((UI.size, UI.line), (14., 22.));
        assert_eq!(SMALL.size, 13.);
        assert_eq!(SMALL_TIGHT.size, 12.);
        assert_eq!((LABEL.size, LABEL.line), (12., 16.));
        assert_eq!(SIDEBAR_LABEL.size, 11.);
        assert_eq!(COUNT.size, 12.);
        assert_eq!((PILL.size, PILL.line), (12., 20.));
        assert_eq!(REF_LABEL.size, 11.);
        assert_eq!((WORKSPACE_NAME.size, TAG.size), (15., 14.));

        let scale = [
            PAGE_TITLE.size,
            DAY_TITLE.size,
            SECTION.size,
            EMPTY_DAY_TITLE.size,
            BODY.size,
            UI.size,
            SMALL.size,
            SMALL_TIGHT.size,
        ];
        assert!(
            scale.windows(2).all(|w| w[0] > w[1]),
            "the scale descends: {scale:?}"
        );
        const {
            assert!(
                BODY.size > REFERENCE.size && REFERENCE.size >= UI.size,
                "reference text sits under block text, never under UI text"
            )
        };
        for role in [
            PAGE_TITLE,
            DAY_TITLE,
            SECTION,
            EMPTY_DAY_TITLE,
            BODY,
            REFERENCE,
            UI,
            SMALL,
            SMALL_TIGHT,
            LABEL,
            SIDEBAR_LABEL,
            COUNT,
        ] {
            assert!(
                role.line >= role.size,
                "the line box holds the role: {role:?}"
            );
        }
    }

    /// PG-3: the three outline steps, each below the title and above the body.
    #[test]
    fn outline_headings_step_down_from_the_title() {
        assert_eq!((H1_SIZE, H2_SIZE, H3_SIZE), (20., 18., 17.));
        let mut last = TITLE_SIZE;
        for level in 1..=3 {
            let (size, line) = heading_metrics(level);
            assert!(size < last && size > BODY_SIZE, "level {level}: {size}");
            assert!(line >= size, "the line box holds level {level}: {line}");
            last = size;
        }
        assert!(
            heading_metrics(1).1 > heading_metrics(2).1
                && heading_metrics(2).1 > heading_metrics(3).1,
            "each heading takes less vertical room than the one above it"
        );
    }

    /// WCAG relative luminance of an sRGB colour.
    fn luminance(c: Hsla) -> f32 {
        let c = Rgba::from(c);
        let f = |v: f32| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
    }

    fn contrast(a: Hsla, b: Hsla) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        let (hi, lo) = if a > b { (a, b) } else { (b, a) };
        (hi + 0.05) / (lo + 0.05)
    }
}
