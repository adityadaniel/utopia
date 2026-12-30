//! Appearance preferences (Settings → Appearance): which font the notes and the interface
//! are set in.
//!
//! They live in `<config dir>/settings.json`, next to `keymap.json` and resolved the same way
//! (`UTOPIA_CONFIG_DIR`). Window and UI preferences are local to the machine and never sync
//! (§12.5, architecture rule 9), so nothing here goes near a CRDT shard. The file is a small
//! versioned object meant to grow more general preferences:
//!
//! ```json
//! {
//!   "version": 1,
//!   "font": "ibm-plex-sans",
//!   "density": "normal",
//!   "indent": "wide",
//!   "smooth_caret": false,
//!   "ref_children": 2,
//!   "pinned": [],
//!   "right_sidebar_width": 380.0,
//!   "view_mode": "single",
//!   "sync_realtime": "always",
//!   "sf_variants": ["cv07", "cv06"]
//! }
//! ```
//!
//! `font` is `"system"` (the default) or `"ibm-plex-sans"`; `density` is
//! `"tight"`, `"normal"` (the default) or `"relaxed"` (ALL-5; the older `"compact"` and
//! `"comfortable"` still read, as tight and normal); `indent` is `"wide"` (the
//! default, DESIGN.md §3.1's 45 px step) or `"narrow"` (26 px); `smooth_caret` is false
//! by default (DESIGN.md §2.6); `ref_children` is how many
//! children a Linked Reference shows inline, 0 to `REF_CHILDREN_MAX` (LR-4, default 2,
//! 0 folds every child behind the "+N more" chip); `pinned` is the list of page ids the
//! sidebars keep, in the order they were pinned — one list shared by the left sidebar's
//! Pinned group (SB-3) and the right sidebar's Pinned tab (RS-3); `right_sidebar_width`
//! is the width that sidebar was dragged to (RS-4); `view_mode` is `"single"` (the default)
//! or `"panes"`, the main area's view mode (DESIGN.md §4.4, SP-6); `sync_realtime` is
//! `"always"` (the default) or `"while_active"`, how long the realtime WebSocket stays open
//! while sync runs (§12.3, `crate::sync_runner::LiveUpdates`); `sf_variants` lists the SF Pro
//! character variants the System font turns on ([`SF_VARIANTS`], AP-1). A missing file means defaults; an
//! unreadable file, an unknown value or a newer version is logged and read as far as it can
//! be, never a panic (rule 11). Keys this version does not know are kept when the file is
//! rewritten, so a newer release's preferences survive a round trip through an older one.

use gpui::{App, FontFeatures, Global, SharedString, Styled};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use utopia_core::PageId;

use crate::fonts::{
    register_geist, register_ibm_plex_mono, register_ibm_plex_sans, GEIST_SANS, IBM_PLEX_SANS,
};
pub use crate::pane_stack::ViewMode;

mod cards;
mod choice;
mod frame;
use crate::theme::{BODY_SIZE, CHILD_INDENT, NARROW_INDENT};
pub use cards::{page_cards, PageCards};
pub use choice::{set_choice, Choice};
pub use frame::{sidebar_icons, window_material, SidebarIcons, WindowMaterial};

pub const FILE: &str = "settings.json";
pub const VERSION: u64 = 1;
/// How many children a Linked Reference shows inline by default (LR-4).
pub const DEFAULT_REF_CHILDREN: usize = 2;
/// The largest "Children shown in references" the Appearance tab offers.
pub const REF_CHILDREN_MAX: usize = 3;

/// The font the UI and notes are set in, with the mono font that pairs with it for labels
/// and code (`theme::label_mono`, `theme::code_mono`, DESIGN.md §2.2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UiFont {
    /// The platform's UI font (SF Pro on macOS). The default (DESIGN.md §2.2).
    #[default]
    System,
    /// IBM Plex Sans, bundled with the app (`crate::fonts`), for readers who prefer it.
    IbmPlexSans,
    /// Geist, with Geist Mono for labels and code: Vercel's pair, bundled (`crate::fonts`).
    Geist,
}

impl UiFont {
    pub const ALL: &'static [UiFont] = &[UiFont::System, UiFont::IbmPlexSans, UiFont::Geist];

    /// How `settings.json` spells it.
    pub fn key(self) -> &'static str {
        match self {
            UiFont::System => "system",
            UiFont::IbmPlexSans => "ibm-plex-sans",
            UiFont::Geist => "geist",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|f| f.key() == key)
    }

    pub fn label(self) -> &'static str {
        match self {
            UiFont::System => "System",
            UiFont::IbmPlexSans => "IBM Plex Sans",
            UiFont::Geist => "Geist",
        }
    }

    /// The family gpui is asked for.
    pub fn family(self) -> &'static str {
        match self {
            UiFont::System => ".SystemUIFont",
            UiFont::IbmPlexSans => IBM_PLEX_SANS,
            UiFont::Geist => GEIST_SANS,
        }
    }

    /// The mono family for labels, counts, shortcuts and weekday labels that pairs with
    /// this font (DESIGN.md §2.2): SF Mono, IBM Plex Mono or Geist Mono.
    pub fn label_mono(self) -> &'static str {
        match self {
            UiFont::System => crate::theme::SF_MONO,
            UiFont::IbmPlexSans => crate::fonts::IBM_PLEX_MONO,
            UiFont::Geist => crate::fonts::GEIST_MONO,
        }
    }

    /// The monospace family for code that pairs with this font: SF Mono, Menlo or Geist
    /// Mono.
    pub fn code_mono(self) -> &'static str {
        match self {
            UiFont::System => crate::theme::SF_MONO,
            UiFont::IbmPlexSans => "Menlo",
            UiFont::Geist => crate::fonts::GEIST_MONO,
        }
    }

    /// The OpenType features set with the family: System turns on the [`SF_VARIANTS`] in
    /// `sf_variants` (AP-1). Only `cv` tags are offered: SF Mono, which inherits them from
    /// the window root, has none, while its `ss03`/`ss04` would change its own digits.
    pub fn features(self, sf_variants: &[String]) -> FontFeatures {
        match self {
            UiFont::System => sf_features(sf_variants.iter().map(String::as_str)),
            UiFont::IbmPlexSans | UiFont::Geist => FontFeatures::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SfVariant {
    pub tag: &'static str,
    pub label: &'static str,
    pub sample: &'static str,
}

pub const SF_VARIANTS: &[SfVariant] = &[
    SfVariant {
        tag: "cv07",
        label: "One-storey a",
        sample: "a",
    },
    SfVariant {
        tag: "cv06",
        label: "Tailed lowercase l",
        sample: "l",
    },
    SfVariant {
        tag: "cv05",
        label: "Serifed capital I",
        sample: "I",
    },
    SfVariant {
        tag: "cv03",
        label: "Serifed capital J",
        sample: "J",
    },
    SfVariant {
        tag: "cv12",
        label: "Serifed one",
        sample: "1",
    },
    SfVariant {
        tag: "cv02",
        label: "Open four",
        sample: "4",
    },
    SfVariant {
        tag: "cv01",
        label: "Straight-sided six and nine",
        sample: "69",
    },
    SfVariant {
        tag: "cv08",
        label: "Slashed zero",
        sample: "0",
    },
    SfVariant {
        tag: "cv04",
        label: "Vertically centred colon",
        sample: "10:45",
    },
    SfVariant {
        tag: "cv09",
        label: "Small dollar sign",
        sample: "$5",
    },
];

pub const DEFAULT_SF_VARIANTS: &[&str] = &["cv07", "cv06"];

pub fn sf_variant(tag: &str) -> Option<&'static SfVariant> {
    SF_VARIANTS.iter().find(|v| v.tag == tag)
}

pub fn sf_features<'a>(tags: impl IntoIterator<Item = &'a str>) -> FontFeatures {
    let tags: Vec<&str> = tags.into_iter().collect();
    FontFeatures(Arc::new(
        SF_VARIANTS
            .iter()
            .filter(|v| tags.contains(&v.tag))
            .map(|v| (v.tag.to_string(), 1))
            .collect(),
    ))
}

fn default_sf_variants() -> Vec<String> {
    DEFAULT_SF_VARIANTS.iter().map(|t| t.to_string()).collect()
}

/// Sets a [`UiFont`] on an element: its family and its features together, so neither can
/// be set without the other. Children inherit both, as with `font_family`.
pub trait UiFontExt: Styled + Sized {
    fn ui_font_style(self, font: UiFont, cx: &App) -> Self {
        self.family_with_features(font.family(), font.features(&sf_variants(cx)))
    }

    fn family_with_features(mut self, family: &'static str, features: FontFeatures) -> Self {
        let style = self.text_style().get_or_insert_with(Default::default);
        style.font_family = Some(family.into());
        // `Some` even when empty, so a Plex sample under a System root drops the features.
        style.font_features = Some(features);
        self
    }
}

impl<E: Styled> UiFontExt for E {}

/// How tightly blocks are set (ALL-5). Local to the machine, like the font. The three
/// options change only the spacing: the body stays at 16 px in each (DESIGN.md §2.2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Density {
    /// 22 px lines (1.375) and 2 px between blocks: the most blocks on the screen.
    Tight,
    /// 24 px lines (1.5) and 2 px between blocks. The default.
    #[default]
    Normal,
    /// 26 px lines (1.625) and 4 px between blocks: the most open.
    Relaxed,
}

impl Density {
    pub const ALL: &'static [Density] = &[Density::Tight, Density::Normal, Density::Relaxed];

    pub fn key(self) -> &'static str {
        match self {
            Density::Tight => "tight",
            Density::Normal => "normal",
            Density::Relaxed => "relaxed",
        }
    }

    /// Also reads the two keys written before the three options existed. `"comfortable"`
    /// was the default, and saving any other preference wrote it too, so it is no choice
    /// and becomes the new default; `"compact"` was chosen, so it stays the tight one.
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "comfortable" => Some(Density::Normal),
            "compact" => Some(Density::Tight),
            _ => Self::ALL.iter().copied().find(|d| d.key() == key),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Density::Tight => "Tight",
            Density::Normal => "Normal",
            Density::Relaxed => "Relaxed",
        }
    }

    pub fn text_size(self) -> f32 {
        BODY_SIZE
    }

    pub fn line_height(self) -> f32 {
        match self {
            Density::Tight => 22.,
            Density::Normal => 24.,
            Density::Relaxed => 26.,
        }
    }

    /// Space between two blocks. Rows take half of it above and half below. It is more
    /// than the space between the lines of one block, so a wrapped block reads as one.
    pub fn block_spacing(self) -> f32 {
        match self {
            Density::Tight | Density::Normal => 2.,
            Density::Relaxed => 4.,
        }
    }
}

/// How far a child row steps right of its parent in the main pane. Local to the machine,
/// like the density; compact panes (the right sidebar, a split) keep their own narrower
/// step whatever this says, because their width decides it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Indent {
    /// DESIGN.md §3.1's 45 px: 31 px margin + 13 px padding + the 1 px thread line.
    #[default]
    Wide,
    /// 26 px: a tighter outline for deep trees.
    Narrow,
}

impl Indent {
    pub const ALL: &'static [Indent] = &[Indent::Wide, Indent::Narrow];

    pub fn key(self) -> &'static str {
        match self {
            Indent::Wide => "wide",
            Indent::Narrow => "narrow",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|d| d.key() == key)
    }

    pub fn label(self) -> &'static str {
        match self {
            Indent::Wide => "Wide",
            Indent::Narrow => "Narrow",
        }
    }

    /// The step in points, per level of depth.
    pub fn step(self) -> f32 {
        match self {
            Indent::Wide => CHILD_INDENT,
            Indent::Narrow => NARROW_INDENT,
        }
    }
}

/// How long the realtime WebSocket is kept open (§12.3). Local to the machine, like the
/// font: whether this device listens has nothing to do with the graph's sync settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RealtimeMode {
    /// The socket opens with sync and stays open (the default, and what every release
    /// before this setting did).
    #[default]
    Always,
    /// The socket opens when a window gets focus or the user types or edits, and closes
    /// after two quiet minutes or when the app goes to the background. Polling is
    /// unchanged, so a closed socket costs delivery latency, never correctness.
    WhileActive,
}

impl RealtimeMode {
    pub const ALL: &'static [RealtimeMode] = &[RealtimeMode::Always, RealtimeMode::WhileActive];

    /// How `settings.json` spells it.
    pub fn key(self) -> &'static str {
        match self {
            RealtimeMode::Always => "always",
            RealtimeMode::WhileActive => "while_active",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|m| m.key() == key)
    }

    pub fn label(self) -> &'static str {
        match self {
            RealtimeMode::Always => "Always",
            RealtimeMode::WhileActive => "Only while I'm using Utopia",
        }
    }
}

/// The right sidebar's width as it was before the setting existed.
pub const RIGHT_SIDEBAR_DEFAULT_WIDTH: f32 = 380.;
/// Narrow enough to leave a readable page beside it, wide enough for a reference.
pub const RIGHT_SIDEBAR_MIN_WIDTH: f32 = 240.;
pub const RIGHT_SIDEBAR_MAX_WIDTH: f32 = 640.;

/// Keep a width — dragged, typed or read from a file — inside what the layout can show.
pub fn clamp_sidebar_width(width: f32) -> f32 {
    if width.is_finite() {
        width.clamp(RIGHT_SIDEBAR_MIN_WIDTH, RIGHT_SIDEBAR_MAX_WIDTH)
    } else {
        RIGHT_SIDEBAR_DEFAULT_WIDTH
    }
}

/// What `settings.json` holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Prefs {
    pub font: UiFont,
    pub density: Density,
    pub indent: Indent,
    pub smooth_caret: bool,
    pub vim: bool,
    /// Children shown inline under a referencing block (LR-4); 0 folds them all.
    pub ref_children: usize,
    /// Page ids kept at the top of the sidebar, in the order they were pinned (SB-3), and
    /// listed in the right sidebar's Pinned tab (RS-3). Local state: a pin is a pointer to
    /// a page, not a property of the page, so it never goes into a CRDT shard (rule 9).
    pub pinned: Vec<PageId>,
    /// How wide the right sidebar is, in points (RS-4). Clamped to
    /// [`RIGHT_SIDEBAR_MIN_WIDTH`]..=[`RIGHT_SIDEBAR_MAX_WIDTH`] when read and written.
    pub right_sidebar_width: f32,
    /// Panes or Single (DESIGN.md §4.4, SP-6): an app setting, not per page.
    pub view_mode: ViewMode,
    pub page_cards: PageCards,
    pub sidebar_icons: SidebarIcons,
    pub window_material: WindowMaterial,
    /// How long the realtime WebSocket stays open (§12.3). This lives here rather than in
    /// the per-graph sync preferences: that struct denies unknown fields, so a newer app
    /// writing a key there would make an older one read the whole file as Off.
    pub sync_realtime: RealtimeMode,
    pub sf_variants: Vec<String>,
    /// Keys this version does not understand, written back untouched.
    rest: Map<String, Value>,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            font: UiFont::default(),
            density: Density::default(),
            indent: Indent::default(),
            smooth_caret: false,
            vim: false,
            ref_children: DEFAULT_REF_CHILDREN,
            pinned: Vec::new(),
            right_sidebar_width: RIGHT_SIDEBAR_DEFAULT_WIDTH,
            view_mode: ViewMode::default(),
            page_cards: PageCards::default(),
            sidebar_icons: SidebarIcons::default(),
            window_material: WindowMaterial::default(),
            sync_realtime: RealtimeMode::default(),
            sf_variants: default_sf_variants(),
            rest: Map::new(),
        }
    }
}

impl Prefs {
    pub fn from_json(json: &str) -> (Self, Vec<String>) {
        let mut warnings = Vec::new();
        let mut rest = match serde_json::from_str::<Value>(json) {
            Ok(Value::Object(m)) => m,
            Ok(_) => {
                warnings.push(format!("{FILE}: expected an object; using the defaults"));
                return (Self::default(), warnings);
            }
            Err(e) => {
                warnings.push(format!("{FILE}: {e}; using the defaults"));
                return (Self::default(), warnings);
            }
        };
        match rest.remove("version") {
            Some(Value::Number(n)) if n.as_u64() == Some(VERSION) => {}
            None => {}
            Some(v) => warnings.push(format!(
                "{FILE}: version {v} is not {VERSION}; reading what this version understands"
            )),
        }
        let font = match rest.remove("font") {
            None => UiFont::default(),
            Some(Value::String(s)) => UiFont::from_key(&s).unwrap_or_else(|| {
                warnings.push(format!(
                    "{FILE}: unknown font {s:?}; using {}",
                    UiFont::default().label()
                ));
                UiFont::default()
            }),
            Some(v) => {
                warnings.push(format!(
                    "{FILE}: font should be a string, not {v}; using {}",
                    UiFont::default().label()
                ));
                UiFont::default()
            }
        };
        let density = match rest.remove("density") {
            None => Density::default(),
            Some(Value::String(s)) => Density::from_key(&s).unwrap_or_else(|| {
                warnings.push(format!(
                    "{FILE}: unknown density {s:?}; using {}",
                    Density::default().label()
                ));
                Density::default()
            }),
            Some(v) => {
                warnings.push(format!(
                    "{FILE}: density should be a string, not {v}; using {}",
                    Density::default().label()
                ));
                Density::default()
            }
        };
        let view_mode = match rest.remove("view_mode") {
            None => ViewMode::default(),
            Some(Value::String(s)) => ViewMode::from_key(&s).unwrap_or_else(|| {
                warnings.push(format!("{FILE}: unknown view_mode {s:?}; using single"));
                ViewMode::default()
            }),
            Some(v) => {
                warnings.push(format!(
                    "{FILE}: view_mode should be a string, not {v}; using single"
                ));
                ViewMode::default()
            }
        };
        let sync_realtime = match rest.remove("sync_realtime") {
            None => RealtimeMode::default(),
            Some(Value::String(s)) => RealtimeMode::from_key(&s).unwrap_or_else(|| {
                warnings.push(format!(
                    "{FILE}: unknown sync_realtime {s:?}; using {}",
                    RealtimeMode::default().label()
                ));
                RealtimeMode::default()
            }),
            Some(v) => {
                warnings.push(format!(
                    "{FILE}: sync_realtime should be a string, not {v}; using {}",
                    RealtimeMode::default().label()
                ));
                RealtimeMode::default()
            }
        };
        let page_cards = choice::take(&mut rest, &mut warnings);
        let sidebar_icons = choice::take(&mut rest, &mut warnings);
        let window_material = choice::take(&mut rest, &mut warnings);
        let indent = match rest.remove("indent") {
            None => Indent::default(),
            Some(Value::String(s)) => Indent::from_key(&s).unwrap_or_else(|| {
                warnings.push(format!("{FILE}: unknown indent {s:?}; using Wide"));
                Indent::default()
            }),
            Some(v) => {
                warnings.push(format!(
                    "{FILE}: indent should be a string, not {v}; using Wide"
                ));
                Indent::default()
            }
        };
        let smooth_caret = match rest.remove("smooth_caret") {
            None => false,
            Some(Value::Bool(on)) => on,
            Some(v) => {
                warnings.push(format!(
                    "{FILE}: smooth_caret should be a boolean, not {v}; using false"
                ));
                false
            }
        };
        let vim = match rest.remove("vim") {
            None => false,
            Some(Value::Bool(on)) => on,
            Some(v) => {
                warnings.push(format!(
                    "{FILE}: vim should be a boolean, not {v}; using false"
                ));
                false
            }
        };
        let right_sidebar_width = match rest.remove("right_sidebar_width") {
            None => RIGHT_SIDEBAR_DEFAULT_WIDTH,
            Some(Value::Number(n)) => match n.as_f64() {
                Some(w) if w.is_finite() => clamp_sidebar_width(w as f32),
                _ => {
                    warnings.push(format!(
                        "{FILE}: right_sidebar_width {n} is not a width; using \
                         {RIGHT_SIDEBAR_DEFAULT_WIDTH}"
                    ));
                    RIGHT_SIDEBAR_DEFAULT_WIDTH
                }
            },
            Some(v) => {
                warnings.push(format!(
                    "{FILE}: right_sidebar_width should be a number, not {v}; using \
                     {RIGHT_SIDEBAR_DEFAULT_WIDTH}"
                ));
                RIGHT_SIDEBAR_DEFAULT_WIDTH
            }
        };
        let ref_children = match rest.remove("ref_children") {
            None => DEFAULT_REF_CHILDREN,
            Some(Value::Number(n)) => match n.as_u64() {
                Some(n) if n <= REF_CHILDREN_MAX as u64 => n as usize,
                _ => {
                    warnings.push(format!(
                        "{FILE}: ref_children should be 0 to {REF_CHILDREN_MAX}, not {n}; \
                         using {DEFAULT_REF_CHILDREN}"
                    ));
                    DEFAULT_REF_CHILDREN
                }
            },
            Some(v) => {
                warnings.push(format!(
                    "{FILE}: ref_children should be a number, not {v}; \
                     using {DEFAULT_REF_CHILDREN}"
                ));
                DEFAULT_REF_CHILDREN
            }
        };
        let pinned = match rest.remove("pinned") {
            None => Vec::new(),
            Some(Value::Array(items)) => {
                let mut pinned: Vec<PageId> = Vec::with_capacity(items.len());
                for item in items {
                    match item {
                        Value::String(id) if !id.is_empty() => {
                            let id = PageId(id);
                            if !pinned.contains(&id) {
                                pinned.push(id);
                            }
                        }
                        other => warnings.push(format!(
                            "{FILE}: ignoring pinned page {other}; page ids are strings"
                        )),
                    }
                }
                pinned
            }
            Some(v) => {
                warnings.push(format!(
                    "{FILE}: pinned should be a list of page ids, not {v}; using none"
                ));
                Vec::new()
            }
        };
        let sf_variants = match rest.remove("sf_variants") {
            None => default_sf_variants(),
            Some(Value::Array(items)) => {
                let mut on: Vec<String> = Vec::with_capacity(items.len());
                for item in items {
                    match item {
                        Value::String(tag) => {
                            if sf_variant(&tag).is_none() {
                                warnings.push(format!(
                                    "{FILE}: SF Pro variant {tag:?} is not one this version \
                                     offers; keeping it but not applying it"
                                ));
                            }
                            if !on.contains(&tag) {
                                on.push(tag);
                            }
                        }
                        other => warnings.push(format!(
                            "{FILE}: ignoring SF Pro variant {other}; variants are tags"
                        )),
                    }
                }
                on
            }
            Some(v) => {
                warnings.push(format!(
                    "{FILE}: sf_variants should be a list of tags, not {v}; using the defaults"
                ));
                default_sf_variants()
            }
        };
        // The branch this preference came from stored the sidebar pins under
        // `pinned_pages`; the left sidebar's group (SB-3) and the right sidebar's tab (RS-3)
        // now share `pinned`, so fold the old list in rather than dropping it.
        let mut pinned = pinned;
        match rest.remove("pinned_pages") {
            None => {}
            Some(Value::Array(items)) => {
                for item in items {
                    match item {
                        Value::String(id) if !id.is_empty() => {
                            let id = PageId(id);
                            if !pinned.contains(&id) {
                                pinned.push(id);
                            }
                        }
                        other => warnings.push(format!(
                            "{FILE}: ignoring pinned page {other}; page ids are strings"
                        )),
                    }
                }
            }
            Some(v) => warnings.push(format!(
                "{FILE}: pinned_pages should be a list of page ids, not {v}; ignoring it"
            )),
        }
        (
            Self {
                font,
                density,
                indent,
                page_cards,
                sidebar_icons,
                window_material,
                smooth_caret,
                vim,
                ref_children,
                pinned,
                right_sidebar_width,
                view_mode,
                sync_realtime,
                sf_variants,
                rest,
            },
            warnings,
        )
    }

    pub fn to_json(&self) -> String {
        let mut m = Map::new();
        m.insert("version".into(), VERSION.into());
        m.insert("font".into(), self.font.key().into());
        m.insert("density".into(), self.density.key().into());
        m.insert("indent".into(), self.indent.key().into());
        m.insert("smooth_caret".into(), self.smooth_caret.into());
        m.insert("vim".into(), self.vim.into());
        m.insert(
            "right_sidebar_width".into(),
            serde_json::Number::from_f64(clamp_sidebar_width(self.right_sidebar_width) as f64)
                .map_or(Value::Null, Value::Number),
        );
        m.insert("ref_children".into(), self.ref_children.into());
        m.insert("view_mode".into(), self.view_mode.key().into());
        m.insert("page_cards".into(), self.page_cards.key().into());
        m.insert("sidebar_icons".into(), self.sidebar_icons.key().into());
        m.insert("window_material".into(), self.window_material.key().into());
        m.insert("sync_realtime".into(), self.sync_realtime.key().into());
        m.insert(
            "sf_variants".into(),
            Value::Array(
                self.sf_variants
                    .iter()
                    .map(|t| Value::String(t.clone()))
                    .collect(),
            ),
        );
        m.insert(
            "pinned".into(),
            Value::Array(
                self.pinned
                    .iter()
                    .map(|p| Value::String(p.as_str().to_string()))
                    .collect(),
            ),
        );
        for (k, v) in &self.rest {
            m.insert(k.clone(), v.clone());
        }
        serde_json::to_string_pretty(&Value::Object(m)).unwrap_or_default() + "\n"
    }

    /// Defaults when there is no file; a warning when there is one that cannot be read.
    pub fn load(config_dir: &Path) -> (Self, Vec<String>) {
        match std::fs::read_to_string(config_dir.join(FILE)) {
            Ok(s) => Self::from_json(&s),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Self::default(), Vec::new()),
            Err(e) => (
                Self::default(),
                vec![format!("{FILE}: {e}; using the defaults")],
            ),
        }
    }

    /// Write atomically: a crash mid-write leaves the old file, never half a new one.
    pub fn save(&self, config_dir: &Path) -> std::io::Result<()> {
        utopia_api::atomic::write(&config_dir.join(FILE), self.to_json().as_bytes())
    }
}

/// The preferences in force, shared by every window.
#[derive(Default)]
pub struct Appearance {
    pub prefs: Prefs,
    /// Where `settings.json` lives (set by [`install`]); empty in tests that never install
    /// one, where preferences still apply for the session but are not written.
    config_dir: PathBuf,
    plex_registered: bool,
    mono_registered: bool,
    geist_registered: bool,
}

impl Global for Appearance {}

/// Read `settings.json` and put it in force. Returns the warnings, already logged.
pub fn install(cx: &mut App, config_dir: &Path) -> Vec<String> {
    let (prefs, warnings) = Prefs::load(config_dir);
    for w in &warnings {
        eprintln!("utopia: {w}");
    }
    let font = prefs.font;
    crate::theme::set_mono_pair(font);
    cx.set_global(Appearance {
        prefs,
        config_dir: config_dir.to_path_buf(),
        plex_registered: false,
        mono_registered: false,
        geist_registered: false,
    });
    apply(cx, font);
    warnings
}

/// The font in force. The bundled IBM Plex Sans when nothing was installed (tests, early
/// startup), matching `settings.json`'s default (DESIGN.md §2.2).
pub fn ui_font(cx: &App) -> UiFont {
    cx.try_global::<Appearance>()
        .map_or(UiFont::default(), |a| a.prefs.font)
}

pub fn sf_variants(cx: &App) -> Vec<String> {
    cx.try_global::<Appearance>()
        .map_or_else(default_sf_variants, |a| a.prefs.sf_variants.clone())
}

pub fn sf_variant_on(cx: &App, tag: &str) -> bool {
    sf_variants(cx).iter().any(|t| t == tag)
}

pub fn set_sf_variant(cx: &mut App, tag: &str, on: bool, config_dir: &Path) -> std::io::Result<()> {
    let a = cx.default_global::<Appearance>();
    let at = a.prefs.sf_variants.iter().position(|t| t == tag);
    match (at, on) {
        (None, true) => a.prefs.sf_variants.push(tag.to_string()),
        (Some(i), false) => {
            a.prefs.sf_variants.remove(i);
        }
        _ => {}
    }
    cx.refresh_windows();
    save_if_installed(cx, config_dir)
}

pub fn reset_sf_variants(cx: &mut App, config_dir: &Path) -> std::io::Result<()> {
    cx.default_global::<Appearance>().prefs.sf_variants = default_sf_variants();
    cx.refresh_windows();
    save_if_installed(cx, config_dir)
}

fn save_if_installed(cx: &App, config_dir: &Path) -> std::io::Result<()> {
    if config_dir.as_os_str().is_empty() {
        return Ok(());
    }
    cx.global::<Appearance>().prefs.save(config_dir)
}

/// The family every window's root sets, so all text below it follows the setting.
pub fn font_family(cx: &App) -> SharedString {
    ui_font(cx).family().into()
}

/// The density in force. The default (Normal) when nothing was installed (tests, early startup).
pub fn density(cx: &App) -> Density {
    cx.try_global::<Appearance>()
        .map_or(Density::default(), |a| a.prefs.density)
}

/// The main pane's indent step in force. Wide when nothing was installed.
pub fn indent(cx: &App) -> Indent {
    cx.try_global::<Appearance>()
        .map_or(Indent::default(), |a| a.prefs.indent)
}

/// Whether the block editor should animate its painted caret (DESIGN.md §2.6).
pub fn smooth_caret(cx: &App) -> bool {
    cx.try_global::<Appearance>()
        .is_some_and(|a| a.prefs.smooth_caret)
}

pub fn vim(cx: &App) -> bool {
    cx.try_global::<Appearance>().is_some_and(|a| a.prefs.vim)
}

pub fn config_dir(cx: &App) -> PathBuf {
    cx.try_global::<Appearance>()
        .map_or_else(PathBuf::new, |a| a.config_dir.clone())
}

/// The right sidebar's width in force (RS-4). 380 when nothing was installed.
pub fn right_sidebar_width(cx: &App) -> f32 {
    cx.try_global::<Appearance>()
        .map_or(RIGHT_SIDEBAR_DEFAULT_WIDTH, |a| {
            clamp_sidebar_width(a.prefs.right_sidebar_width)
        })
}

/// Set the sidebar's width in memory while it is being dragged; the file follows on release
/// through [`remember`] (RS-4: one write per drag, not one per pixel).
pub fn set_right_sidebar_width(cx: &mut App, width: f32) {
    cx.default_global::<Appearance>().prefs.right_sidebar_width = clamp_sidebar_width(width);
    cx.refresh_windows();
}

/// Put the sidebar back to its default width and write that down (Settings → Appearance).
pub fn reset_right_sidebar_width(cx: &mut App, config_dir: &Path) -> std::io::Result<()> {
    cx.default_global::<Appearance>().prefs.right_sidebar_width = RIGHT_SIDEBAR_DEFAULT_WIDTH;
    cx.refresh_windows();
    cx.global::<Appearance>().prefs.save(config_dir)
}

/// The realtime socket policy in force (§12.3). `Always` when nothing was installed (tests,
/// early startup), which is also what the headless daemon does.
pub fn sync_realtime(cx: &App) -> RealtimeMode {
    cx.try_global::<Appearance>()
        .map_or(RealtimeMode::default(), |a| a.prefs.sync_realtime)
}

/// Switch the realtime policy and remember it (Settings → Sync). Open windows notice the
/// changed global and bring their socket in line at once; a failed write is returned, not
/// fatal, so the choice still applies for this session (rule 11).
pub fn set_sync_realtime(
    cx: &mut App,
    mode: RealtimeMode,
    config_dir: &Path,
) -> std::io::Result<()> {
    cx.default_global::<Appearance>().prefs.sync_realtime = mode;
    cx.global::<Appearance>().prefs.save(config_dir)
}

/// The view mode in force (DESIGN.md §4.4). Single when nothing was installed.
pub fn view_mode(cx: &App) -> ViewMode {
    cx.try_global::<Appearance>()
        .map_or(ViewMode::default(), |a| a.prefs.view_mode)
}

/// Switch the view mode and remember it (SP-6). A failed write is returned, not fatal: the
/// mode still applies for this session (rule 11).
pub fn set_view_mode(cx: &mut App, mode: ViewMode) -> std::io::Result<()> {
    cx.default_global::<Appearance>().prefs.view_mode = mode;
    remember(cx)
}

/// How many children a Linked Reference shows inline (LR-4), clamped to the offered range.
pub fn ref_children(cx: &App) -> usize {
    cx.try_global::<Appearance>()
        .map_or(DEFAULT_REF_CHILDREN, |a| a.prefs.ref_children)
        .min(REF_CHILDREN_MAX)
}

/// Pages pinned to the top of the sidebar, in pin order (SB-3). Empty when nothing was
/// installed (tests, early startup).
pub fn pinned(cx: &App) -> Vec<PageId> {
    cx.try_global::<Appearance>()
        .map_or_else(Vec::new, |a| a.prefs.pinned.clone())
}

pub fn is_pinned(cx: &App, page: &PageId) -> bool {
    cx.try_global::<Appearance>()
        .is_some_and(|a| a.prefs.pinned.contains(page))
}

/// Pin or unpin `page` (SB-3) and remember it in `settings.json`. Returns the new state.
/// A failed write is returned, not fatal: the pin still applies for this session (rule 11).
pub fn toggle_pinned(cx: &mut App, page: &PageId) -> std::io::Result<bool> {
    let a = cx.default_global::<Appearance>();
    let on = match a.prefs.pinned.iter().position(|p| p == page) {
        Some(i) => {
            a.prefs.pinned.remove(i);
            false
        }
        None => {
            a.prefs.pinned.push(page.clone());
            true
        }
    };
    let saved = remember(cx);
    // The sidebar and an open page menu both show the pin state.
    cx.refresh_windows();
    saved.map(|()| on)
}

/// Unpin every page (Settings → Appearance). Returns whether a write failed.
pub fn clear_pinned(cx: &mut App) -> std::io::Result<()> {
    cx.default_global::<Appearance>().prefs.pinned.clear();
    let saved = remember(cx);
    cx.refresh_windows();
    saved
}

/// Write the preferences in force to the installed `settings.json`; nothing to do for a
/// test that never installed a config dir. A view that owns a preference (a pin, the right
/// sidebar's dragged width, RS-4) calls this instead of being handed the path.
pub fn remember(cx: &mut App) -> std::io::Result<()> {
    let a = cx.default_global::<Appearance>();
    if a.config_dir.as_os_str().is_empty() {
        return Ok(());
    }
    a.prefs.save(&a.config_dir)
}

/// Switch font in every open window now, and remember it in `config_dir/settings.json`.
/// A failed write is returned, not fatal: the font still applies for this session.
pub fn set_font(cx: &mut App, font: UiFont, config_dir: &Path) -> std::io::Result<()> {
    apply(cx, font);
    cx.global::<Appearance>().prefs.save(config_dir)
}

/// Switch density in every open window now and remember it (rule 9: local UI state).
pub fn set_density(cx: &mut App, density: Density, config_dir: &Path) -> std::io::Result<()> {
    cx.default_global::<Appearance>().prefs.density = density;
    cx.refresh_windows();
    cx.global::<Appearance>().prefs.save(config_dir)
}

/// Switch the indent step in every window and remember it.
pub fn set_indent(cx: &mut App, indent: Indent, config_dir: &Path) -> std::io::Result<()> {
    cx.default_global::<Appearance>().prefs.indent = indent;
    cx.refresh_windows();
    cx.global::<Appearance>().prefs.save(config_dir)
}

/// Apply the preference in every window and save it (PRD §12.5, local UI state).
pub fn set_smooth_caret(cx: &mut App, on: bool, config_dir: &Path) -> std::io::Result<()> {
    cx.default_global::<Appearance>().prefs.smooth_caret = on;
    cx.refresh_windows();
    cx.global::<Appearance>().prefs.save(config_dir)
}

pub fn set_vim(cx: &mut App, on: bool, config_dir: &Path) -> std::io::Result<()> {
    cx.default_global::<Appearance>().prefs.vim = on;
    cx.refresh_windows();
    if config_dir.as_os_str().is_empty() {
        return Ok(());
    }
    cx.global::<Appearance>().prefs.save(config_dir)
}

/// Change how many children a reference shows inline (LR-4) and remember it. Open reference
/// panels notice the change on their next render and rebuild their rows.
pub fn set_ref_children(cx: &mut App, count: usize, config_dir: &Path) -> std::io::Result<()> {
    cx.default_global::<Appearance>().prefs.ref_children = count.min(REF_CHILDREN_MAX);
    cx.refresh_windows();
    cx.global::<Appearance>().prefs.save(config_dir)
}

/// Make `font` drawable: the bundled faces are handed to gpui the first time they are
/// needed (the setting, or Settings showing a sample of each choice), not at every launch.
/// IBM Plex Mono is registered whatever the UI font is: labels, counts and shortcuts use
/// it by DESIGN.md §2.2, not by preference.
pub fn load_font(cx: &mut App, font: UiFont) {
    let (mono, sans, geist) = {
        let a = cx.default_global::<Appearance>();
        let mono = !a.mono_registered;
        let sans = font == UiFont::IbmPlexSans && !a.plex_registered;
        let geist = font == UiFont::Geist && !a.geist_registered;
        a.mono_registered |= mono;
        a.plex_registered |= sans;
        a.geist_registered |= geist;
        (mono, sans, geist)
    };
    if mono {
        register_ibm_plex_mono(cx);
    }
    if sans {
        register_ibm_plex_sans(cx);
    }
    if geist {
        register_geist(cx);
    }
}

fn apply(cx: &mut App, font: UiFont) {
    load_font(cx, font);
    crate::theme::set_mono_pair(font);
    cx.default_global::<Appearance>().prefs.font = font;
    // Views only re-render when notified; every window reads the font at its root.
    cx.refresh_windows();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ap_1_system_font_defaults_to_the_one_storey_a_and_tailed_l() {
        let defaults = Prefs::default().sf_variants;
        assert_eq!(
            UiFont::System.features(&defaults).tag_value_list(),
            &[("cv07".to_string(), 1), ("cv06".to_string(), 1)]
        );
        assert!(UiFont::IbmPlexSans
            .features(&defaults)
            .tag_value_list()
            .is_empty());
        assert!(UiFont::Geist
            .features(&defaults)
            .tag_value_list()
            .is_empty());
    }

    #[test]
    fn ap_1_features_follow_the_catalogue_and_skip_unknown_tags() {
        let on = vec!["cv08".to_string(), "ss03".to_string(), "cv01".to_string()];
        assert_eq!(
            UiFont::System.features(&on).tag_value_list(),
            &[("cv01".to_string(), 1), ("cv08".to_string(), 1)]
        );
        assert!(UiFont::System.features(&[]).tag_value_list().is_empty());
        for v in SF_VARIANTS {
            assert!(v.tag.starts_with("cv"), "{}: SF Mono has no cv tags", v.tag);
        }
    }

    #[test]
    fn ap_1_sf_variants_missing_empty_and_junk() {
        assert_eq!(Prefs::from_json("{}").0.sf_variants, ["cv07", "cv06"]);
        let (p, w) = Prefs::from_json(r#"{"version": 1, "sf_variants": []}"#);
        assert!(
            p.sf_variants.is_empty(),
            "an empty list turns every variant off"
        );
        assert!(w.is_empty(), "{w:?}");
        let (p, w) =
            Prefs::from_json(r#"{"version": 1, "sf_variants": ["cv08", "cv08", 3, "cv99"]}"#);
        assert_eq!(p.sf_variants, ["cv08", "cv99"]);
        assert_eq!(w.len(), 2, "{w:?}");
        let v: Value = serde_json::from_str(&p.to_json()).unwrap();
        assert_eq!(v["sf_variants"], serde_json::json!(["cv08", "cv99"]));
        let (p, w) = Prefs::from_json(r#"{"version": 1, "sf_variants": "cv08"}"#);
        assert_eq!(p.sf_variants, ["cv07", "cv06"]);
        assert_eq!(w.len(), 1, "{w:?}");
    }

    #[test]
    fn round_trip() {
        let p = Prefs {
            font: UiFont::IbmPlexSans,
            density: Density::Relaxed,
            indent: Indent::Narrow,
            smooth_caret: true,
            vim: true,
            ref_children: 0,
            pinned: vec![PageId("page-a".into()), PageId("page-b".into())],
            right_sidebar_width: 420.0,
            view_mode: ViewMode::Panes,
            ..Default::default()
        };
        let json = p.to_json();
        let v: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            v,
            serde_json::json!({
                "version": 1,
                "font": "ibm-plex-sans",
                "density": "relaxed",
                "indent": "narrow",
                "smooth_caret": true,
                "vim": true,
                "ref_children": 0,
                "pinned": ["page-a", "page-b"],
                "right_sidebar_width": 420.0,
                "view_mode": "panes",
                "page_cards": "separate",
                "sidebar_icons": "gray",
                "window_material": "under_window",
                "sync_realtime": "always",
                "sf_variants": ["cv07", "cv06"],
            })
        );
        assert_eq!(Prefs::from_json(&json), (p, vec![]));

        assert!(!Prefs::default().vim);
        let (p, warnings) = Prefs::from_json(r#"{"version": 1, "vim": 3}"#);
        assert!(!p.vim);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("vim"), "{warnings:?}");
    }

    /// SP-6: the view mode is Single unless the file says Panes; an unknown value is logged
    /// and read as the default, never a failure (rule 11).
    #[test]
    fn sp_6_view_mode_defaults_to_single() {
        assert_eq!(Prefs::default().view_mode, ViewMode::Single);
        let (p, w) = Prefs::from_json(r#"{"version": 1, "view_mode": "tabs"}"#);
        assert_eq!(p.view_mode, ViewMode::Single);
        assert_eq!(w.len(), 1, "{w:?}");
        let (p, w) = Prefs::from_json(r#"{"version": 1, "view_mode": "panes"}"#);
        assert_eq!((p.view_mode, w), (ViewMode::Panes, vec![]));
    }

    /// §12.3: "Live updates" is a local setting. `always` is the default and what every
    /// earlier release did; `while_active` round-trips; a value this build does not know is
    /// logged and read as `always`, never a failure (rule 11).
    #[test]
    fn sync_realtime_round_trips_and_defaults_to_always() {
        assert_eq!(Prefs::default().sync_realtime, RealtimeMode::Always);
        for (key, want) in [
            ("always", RealtimeMode::Always),
            ("while_active", RealtimeMode::WhileActive),
        ] {
            let (p, warnings) =
                Prefs::from_json(&format!(r#"{{"version": 1, "sync_realtime": "{key}"}}"#));
            assert_eq!(p.sync_realtime, want, "{key}");
            assert!(warnings.is_empty(), "{key}: {warnings:?}");
            let v: Value = serde_json::from_str(&p.to_json()).unwrap();
            assert_eq!(v["sync_realtime"], serde_json::json!(key));
            assert_eq!(Prefs::from_json(&p.to_json()), (p, vec![]), "{key}");
        }
        let (p, warnings) = Prefs::from_json(r#"{"version": 1, "sync_realtime": "sometimes"}"#);
        assert_eq!(p.sync_realtime, RealtimeMode::Always);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("sometimes"), "{warnings:?}");
        let (p, warnings) = Prefs::from_json(r#"{"version": 1, "sync_realtime": true}"#);
        assert_eq!(p.sync_realtime, RealtimeMode::Always);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        // A file from before the setting reads as the default with no complaint.
        let (p, warnings) = Prefs::from_json(r#"{"version": 1, "font": "system"}"#);
        assert_eq!(p.sync_realtime, RealtimeMode::Always);
        assert!(warnings.is_empty(), "{warnings:?}");
    }

    /// Merge fix: the branch before the merge stored the sidebar pins under
    /// `pinned_pages`, and the two lists were merged into one `pinned`. A file written by
    /// that build must keep its pins instead of silently coming up with none.
    #[test]
    fn legacy_pinned_pages_are_migrated() {
        let (p, warnings) = Prefs::from_json(r#"{"version": 1, "pinned_pages": ["a", "b"]}"#);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(p.pinned, [PageId("a".into()), PageId("b".into())]);
        let v: Value = serde_json::from_str(&p.to_json()).unwrap();
        assert_eq!(v["pinned"], serde_json::json!(["a", "b"]));
        assert!(
            v.get("pinned_pages").is_none(),
            "the legacy key is migrated, not left behind: {v}"
        );

        // Both keys (a file already saved after the merge): the shared list wins and the
        // legacy entries it lacks are added once, in pin order.
        let (p, warnings) =
            Prefs::from_json(r#"{"version": 1, "pinned": ["a"], "pinned_pages": ["a", "b", 3]}"#);
        assert_eq!(p.pinned, [PageId("a".into()), PageId("b".into())]);
        assert_eq!(
            warnings.len(),
            1,
            "the junk entry is reported: {warnings:?}"
        );

        // Junk in the legacy key is reported, not a panic (rule 11).
        let (p, warnings) = Prefs::from_json(r#"{"version": 1, "pinned_pages": "a"}"#);
        assert!(p.pinned.is_empty());
        assert_eq!(warnings.len(), 1, "{warnings:?}");
    }

    /// SB-3: pins are page ids in `settings.json`, in pin order; a repeated id counts once
    /// and anything that is not a page id is skipped with a warning, never a panic.
    #[test]
    fn pinned_pages_round_trip_and_degrade() {
        let (p, warnings) = Prefs::from_json(r#"{"version": 1, "pinned": ["a", "a", "b"]}"#);
        assert!(
            warnings.is_empty(),
            "a repeated id is not an error: {warnings:?}"
        );
        assert_eq!(p.pinned, [PageId("a".into()), PageId("b".into())]);
        let v: Value = serde_json::from_str(&p.to_json()).unwrap();
        assert_eq!(v["pinned"], serde_json::json!(["a", "b"]));

        let (p, warnings) = Prefs::from_json(r#"{"version": 1, "pinned": ["a", 3, ""]}"#);
        assert_eq!(p.pinned, [PageId("a".into())], "only page ids survive");
        assert_eq!(warnings.len(), 2, "{warnings:?}");

        let (p, warnings) = Prefs::from_json(r#"{"version": 1, "pinned": "a"}"#);
        assert!(p.pinned.is_empty());
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert_eq!(Prefs::default().pinned, Vec::<PageId>::new());
    }

    /// Rule 11: whatever is in the file, the app comes up, on the default font, and says why.
    #[test]
    fn bad_files_degrade_to_the_default_font() {
        for bad in [
            "",
            "{ not json",
            "[1, 2]",
            r#"{"version": 1, "font": "comic-sans"}"#,
            r#"{"version": 1, "font": 3}"#,
        ] {
            let (p, warnings) = Prefs::from_json(bad);
            assert_eq!(p.font, UiFont::default(), "{bad:?}");
            assert_eq!(warnings.len(), 1, "{bad:?}: {warnings:?}");
        }
    }

    #[test]
    fn missing_keys_are_defaults_without_complaint() {
        assert_eq!(Prefs::from_json("{}"), (Prefs::default(), vec![]));
        assert_eq!(Prefs::default().density, Density::Normal);
        assert_eq!(Prefs::default().font, UiFont::System);
        assert_eq!(
            Prefs::default().ref_children,
            DEFAULT_REF_CHILDREN,
            "LR-4: two children inline unless the user says otherwise"
        );
        assert_eq!(DEFAULT_REF_CHILDREN, 2);
    }

    /// LR-4: a bad "Children shown in references" value falls back to 2 and says so; 0 is a
    /// real choice (fold every child behind the chip), not a missing value.
    #[test]
    fn ref_children_is_read_and_bounded() {
        let (p, warnings) = Prefs::from_json(r#"{"version": 1, "ref_children": 0}"#);
        assert_eq!(p.ref_children, 0);
        assert!(warnings.is_empty());
        let (p, _) = Prefs::from_json(r#"{"version": 1, "ref_children": 3}"#);
        assert_eq!(p.ref_children, 3);
        for bad in ["12", "-1", "\"two\"", "true"] {
            let (p, warnings) =
                Prefs::from_json(&format!(r#"{{"version": 1, "ref_children": {bad}}}"#));
            assert_eq!(p.ref_children, DEFAULT_REF_CHILDREN, "{bad}");
            assert_eq!(warnings.len(), 1, "{bad}: {warnings:?}");
        }
    }

    /// RS-4: the sidebar width is clamped to what the layout can show, and junk is the
    /// default with a warning rather than a panic (rule 11).
    #[test]
    fn the_sidebar_width_is_clamped_and_never_fatal() {
        assert_eq!(clamp_sidebar_width(10.), RIGHT_SIDEBAR_MIN_WIDTH);
        assert_eq!(clamp_sidebar_width(10_000.), RIGHT_SIDEBAR_MAX_WIDTH);
        assert_eq!(clamp_sidebar_width(f32::NAN), RIGHT_SIDEBAR_DEFAULT_WIDTH);
        let (p, w) = Prefs::from_json(r#"{"version": 1, "right_sidebar_width": 480}"#);
        assert_eq!(p.right_sidebar_width, 480.);
        assert!(w.is_empty(), "{w:?}");
        for bad in [
            r#"{"version": 1, "right_sidebar_width": "wide"}"#,
            r#"{"version": 1, "right_sidebar_width": null}"#,
        ] {
            let (p, w) = Prefs::from_json(bad);
            assert_eq!(p.right_sidebar_width, RIGHT_SIDEBAR_DEFAULT_WIDTH, "{bad}");
            assert_eq!(w.len(), 1, "{bad}: {w:?}");
        }
        // A width outside the range is brought back into it on the way in and out.
        let (p, _) = Prefs::from_json(r#"{"version": 1, "right_sidebar_width": 4000}"#);
        assert_eq!(p.right_sidebar_width, RIGHT_SIDEBAR_MAX_WIDTH);
        assert_eq!(
            serde_json::from_str::<Value>(&p.to_json()).unwrap()["right_sidebar_width"],
            serde_json::json!(RIGHT_SIDEBAR_MAX_WIDTH as f64)
        );
    }

    /// An unknown density is the default (normal) one, said out loud, never a panic
    /// (rule 11).
    #[test]
    fn an_unknown_density_falls_back_to_the_default() {
        let (p, warnings) = Prefs::from_json(r#"{"version": 1, "density": "tiny"}"#);
        assert_eq!(p.density, Density::Normal);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("tiny"), "{warnings:?}");
        assert!(warnings[0].contains("Normal"), "{warnings:?}");
    }

    /// A file from before the three options keeps working with no warning: the old
    /// default becomes the new default, and the old tight choice stays tight.
    #[test]
    fn the_older_density_keys_still_read() {
        for (key, want) in [
            ("comfortable", Density::Normal),
            ("compact", Density::Tight),
            ("tight", Density::Tight),
            ("normal", Density::Normal),
            ("relaxed", Density::Relaxed),
        ] {
            let (p, warnings) =
                Prefs::from_json(&format!(r#"{{"version": 1, "density": "{key}"}}"#));
            assert_eq!(p.density, want, "{key}");
            assert!(warnings.is_empty(), "{key}: {warnings:?}");
        }
    }

    /// Each option is 16 px text; a block's lines sit closer than two blocks do.
    #[test]
    fn the_densities_step_in_spacing_only() {
        let pitch = |d: Density| d.line_height() + d.block_spacing();
        assert_eq!(
            Density::ALL.iter().map(|&d| pitch(d)).collect::<Vec<_>>(),
            [24., 26., 30.]
        );
        for &d in Density::ALL {
            assert_eq!(d.text_size(), BODY_SIZE, "{d:?}");
            assert!(d.block_spacing() > 0., "{d:?}");
        }
    }

    /// DESIGN.md §3.1: the indent step is Wide (45 px) unless the file says Narrow; a value
    /// this build does not know is logged and read as Wide (rule 11).
    #[test]
    fn the_indent_step_is_read_and_degrades_to_wide() {
        let (p, warnings) = Prefs::from_json(r#"{"version": 1, "indent": "narrow"}"#);
        assert_eq!((p.indent, p.indent.step()), (Indent::Narrow, NARROW_INDENT));
        assert!(warnings.is_empty(), "{warnings:?}");
        let (p, warnings) = Prefs::from_json(r#"{"version": 1, "indent": "huge"}"#);
        assert_eq!((p.indent, p.indent.step()), (Indent::Wide, CHILD_INDENT));
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("huge"), "{warnings:?}");
        let (p, warnings) = Prefs::from_json(r#"{"version": 1, "indent": 26}"#);
        assert_eq!(p.indent, Indent::Wide);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
    }

    /// A newer release's file: what we know is read, the rest is kept for it.
    #[test]
    fn newer_files_are_read_and_kept() {
        let (p, warnings) =
            Prefs::from_json(r#"{"version": 2, "font": "ibm-plex-sans", "zoom": 1.25}"#);
        assert_eq!(p.font, UiFont::IbmPlexSans);
        assert_eq!(warnings.len(), 1, "the version is mentioned: {warnings:?}");
        let v: Value = serde_json::from_str(&p.to_json()).unwrap();
        assert_eq!(v["zoom"], 1.25);
        assert_eq!(v["version"], 1);
    }

    /// DESIGN.md §3.8 removed the "attribute blocks" choice. A settings file written by the
    /// previous build still loads without a warning, keeps its other preferences, and keeps
    /// the unknown key when it is saved again (rule 11: no user data lost).
    #[test]
    fn a_removed_attribute_blocks_key_survives_a_save() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join(FILE),
            r#"{"version": 1, "font": "system", "density": "compact",
                "attribute-blocks": "blocks", "ref_children": 2, "pinned": []}"#,
        )
        .unwrap();
        let (p, warnings) = Prefs::load(dir.path());
        assert!(
            warnings.is_empty(),
            "the removed key is kept silently: {warnings:?}"
        );
        assert_eq!(p.density, Density::Tight);

        // Saving after another change keeps the key and the rest of the file.
        let p = Prefs {
            font: UiFont::IbmPlexSans,
            ..p
        };
        p.save(dir.path()).unwrap();
        let v: Value =
            serde_json::from_str(&std::fs::read_to_string(dir.path().join(FILE)).unwrap()).unwrap();
        assert_eq!(v["attribute-blocks"], "blocks", "the unknown key survives");
        assert_eq!(v["font"], "ibm-plex-sans");
        assert_eq!(
            v["density"], "tight",
            "the old key is saved under its new name"
        );
        assert_eq!(v["ref_children"], 2);
    }

    #[test]
    fn save_is_atomic_and_load_reads_it_back() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Prefs::load(dir.path()), (Prefs::default(), vec![]));
        let p = Prefs {
            font: UiFont::IbmPlexSans,
            ..Default::default()
        };
        p.save(dir.path()).unwrap();
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(names, [FILE], "no temp file left behind");
        assert_eq!(Prefs::load(dir.path()), (p, vec![]));
    }
}
