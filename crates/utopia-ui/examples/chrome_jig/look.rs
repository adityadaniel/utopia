use gpui::{rgb, App, BorrowAppContext, Global, Hsla, WindowBackgroundAppearance};
use utopia_ui::appearance::{Density, Indent};
use utopia_ui::theme::Theme;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Layout {
    Flat,
    Card,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Backdrop {
    Opaque,
    GpuiBlur,
    Sidebar,
    UnderWindow,
    Header,
    Menu,
    Hud,
    Glass,
}

impl Backdrop {
    pub fn material(self) -> Option<isize> {
        match self {
            Self::Sidebar => Some(7),
            Self::UnderWindow => Some(21),
            Self::Header => Some(10),
            Self::Menu => Some(5),
            Self::Hud => Some(13),
            Self::Opaque | Self::GpuiBlur | Self::Glass => None,
        }
    }

    pub fn gpui(self) -> WindowBackgroundAppearance {
        match self {
            Self::Opaque => WindowBackgroundAppearance::Opaque,
            Self::GpuiBlur => WindowBackgroundAppearance::Blurred,
            _ => WindowBackgroundAppearance::Transparent,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tint {
    Paper,
    Gray,
    Blue,
    Green,
    Rose,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Wallpaper {
    Off,
    Blue,
    Dark,
    Stripes,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Icons {
    Off,
    Gray,
    Color,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Split {
    Stack,
    Cards,
    Joined,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Daily,
    Project,
    Reading,
    Person,
    Partners,
    Essay,
}

impl Page {
    pub const STACK: [Page; 6] = [
        Page::Daily,
        Page::Project,
        Page::Reading,
        Page::Person,
        Page::Partners,
        Page::Essay,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Daily => "Daily Notes",
            Self::Project => "Atlas Launch",
            Self::Reading => "Reading",
            Self::Person => "Ana Ruiz",
            Self::Partners => "Design partners",
            Self::Essay => "Ink & Switch",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    pub preset: usize,
    pub layout: Layout,
    pub backdrop: Backdrop,
    pub tint: Tint,
    pub strength: i32,
    pub inset: i32,
    pub radius: i32,
    pub shadow: bool,
    pub icons: Icons,
    pub title_icon: bool,
    pub calendar: bool,
    pub panes: i32,
    pub page: Page,
    pub split: Split,
    pub pane_gap: i32,
    pub pane_min: i32,
    pub pane_width: i32,
    pub strip: i32,
    pub lift: i32,
    pub lift_size: i32,
    pub shade: i32,
    pub step: i32,
    pub density: Density,
    pub indent: Indent,
    pub text_size: i32,
    pub title_size: i32,
    pub page_width: i32,
    pub sidebar_width: i32,
    pub row_height: i32,
    pub row_radius: i32,
    pub states: bool,
    pub follows_focus: bool,
    pub dark: bool,
    pub wallpaper: Wallpaper,
    pub popover: bool,
}

impl Global for Look {}

pub const PRESETS: [(&str, Look); 4] = [
    ("Today", TODAY),
    (
        "Craft",
        Look {
            preset: 1,
            layout: Layout::Card,
            backdrop: Backdrop::Sidebar,
            tint: Tint::Gray,
            strength: 45,
            inset: 8,
            radius: 12,
            shadow: true,
            icons: Icons::Color,
            ..TODAY
        },
    ),
    (
        "Things",
        Look {
            preset: 2,
            backdrop: Backdrop::Sidebar,
            tint: Tint::Blue,
            strength: 45,
            icons: Icons::Color,
            title_icon: true,
            ..TODAY
        },
    ),
    (
        "Glass",
        Look {
            preset: 3,
            layout: Layout::Card,
            backdrop: Backdrop::Glass,
            tint: Tint::Paper,
            strength: 25,
            inset: 8,
            radius: 16,
            shadow: true,
            icons: Icons::Color,
            title_icon: true,
            ..TODAY
        },
    ),
];

pub const TODAY: Look = Look {
    preset: 0,
    layout: Layout::Flat,
    backdrop: Backdrop::Opaque,
    tint: Tint::Paper,
    strength: 100,
    inset: 0,
    radius: 0,
    shadow: false,
    icons: Icons::Gray,
    title_icon: false,
    calendar: true,
    panes: 4,
    page: Page::Project,
    split: Split::Stack,
    pane_gap: 8,
    pane_min: 400,
    pane_width: 560,
    strip: 40,
    lift: 40,
    lift_size: 28,
    shade: 0,
    step: 0,
    density: Density::Normal,
    indent: Indent::Wide,
    text_size: 16,
    title_size: 30,
    page_width: 760,
    sidebar_width: 260,
    row_height: 32,
    row_radius: 6,
    states: true,
    follows_focus: true,
    dark: false,
    wallpaper: Wallpaper::Off,
    popover: false,
};

impl Look {
    pub fn with_preset(self, preset: Look) -> Look {
        Look {
            dark: self.dark,
            wallpaper: self.wallpaper,
            popover: self.popover,
            follows_focus: self.follows_focus,
            panes: self.panes,
            page: self.page,
            states: self.states,
            ..preset
        }
    }

    pub fn base(self) -> Look {
        self.with_preset(PRESETS[self.preset].1)
    }

    pub fn changes(self) -> Vec<String> {
        let (now, base) = (format!("{self:#?}"), format!("{:#?}", self.base()));
        now.lines()
            .zip(base.lines())
            .filter(|(now, base)| now != base)
            .map(|(now, base)| {
                let old = base.split_once(": ").map_or("", |(_, v)| v);
                format!("{}  (was {})", now.trim(), old.trim_end_matches(','))
            })
            .collect()
    }

    pub fn summary(self) -> String {
        let changes = self.changes();
        let mut lines = vec![format!(
            "Chrome jig: {} preset, {} changed",
            PRESETS[self.preset].0,
            changes.len()
        )];
        lines.extend(changes);
        lines.push(format!("All values:\n{self:#?}"));
        lines.join("\n")
    }

    pub fn cards(self) -> bool {
        self.layout == Layout::Card && self.split == Split::Cards
    }

    pub fn stack(self) -> bool {
        self.layout == Layout::Card && self.split == Split::Stack && self.panes > 1
    }

    pub fn chrome(self, th: &Theme) -> Hsla {
        let base: Hsla = match (self.tint, self.dark) {
            (Tint::Paper, _) => th.shelf,
            (Tint::Gray, false) => rgb(0xEDEDEE).into(),
            (Tint::Gray, true) => rgb(0x1E1E20).into(),
            (Tint::Blue, false) => rgb(0xEAF2FC).into(),
            (Tint::Blue, true) => rgb(0x171D27).into(),
            (Tint::Green, false) => rgb(0xEAF4EC).into(),
            (Tint::Green, true) => rgb(0x172019).into(),
            (Tint::Rose, false) => rgb(0xFAEEF0).into(),
            (Tint::Rose, true) => rgb(0x25191C).into(),
        };
        if self.backdrop == Backdrop::Opaque {
            base
        } else {
            base.opacity(self.strength as f32 / 100.)
        }
    }
}

pub fn install(look: Look, cx: &mut App) {
    cx.set_global(if look.dark {
        Theme::dark()
    } else {
        Theme::light()
    });
    cx.set_global(look);
}

pub fn change(cx: &mut App, f: impl FnOnce(&mut Look)) {
    let mut look = *cx.global::<Look>();
    f(&mut look);
    cx.set_global(if look.dark {
        Theme::dark()
    } else {
        Theme::light()
    });
    cx.update_global::<Look, _>(|l, _| *l = look);
    cx.refresh_windows();
}
