use gpui::{rgb, App, BorrowAppContext, Global, Hsla, WindowBackgroundAppearance};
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
pub struct Look {
    pub layout: Layout,
    pub backdrop: Backdrop,
    pub tint: Tint,
    pub strength: i32,
    pub inset: i32,
    pub radius: i32,
    pub shadow: bool,
    pub color_icons: bool,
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
            layout: Layout::Card,
            backdrop: Backdrop::Sidebar,
            tint: Tint::Gray,
            strength: 45,
            inset: 8,
            radius: 12,
            shadow: true,
            color_icons: true,
            ..TODAY
        },
    ),
    (
        "Things",
        Look {
            backdrop: Backdrop::Sidebar,
            tint: Tint::Blue,
            strength: 45,
            color_icons: true,
            ..TODAY
        },
    ),
    (
        "Glass",
        Look {
            layout: Layout::Card,
            backdrop: Backdrop::Glass,
            tint: Tint::Paper,
            strength: 25,
            inset: 8,
            radius: 16,
            shadow: true,
            color_icons: true,
            ..TODAY
        },
    ),
];

pub const TODAY: Look = Look {
    layout: Layout::Flat,
    backdrop: Backdrop::Opaque,
    tint: Tint::Paper,
    strength: 100,
    inset: 0,
    radius: 0,
    shadow: false,
    color_icons: false,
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
            ..preset
        }
    }

    pub fn is_preset(self, preset: Look) -> bool {
        self == self.with_preset(preset)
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
