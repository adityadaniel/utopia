use gpui::App;

use super::{Appearance, Choice, Prefs};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SidebarIcons {
    #[default]
    Gray,
    Color,
}

impl Choice for SidebarIcons {
    const NAME: &'static str = "sidebar_icons";
    const ALL: &'static [Self] = &[SidebarIcons::Gray, SidebarIcons::Color];

    fn key(self) -> &'static str {
        match self {
            SidebarIcons::Gray => "gray",
            SidebarIcons::Color => "color",
        }
    }

    fn label(self) -> &'static str {
        match self {
            SidebarIcons::Gray => "Gray",
            SidebarIcons::Color => "Color",
        }
    }

    fn help(self) -> &'static str {
        match self {
            SidebarIcons::Gray => "Daily Notes and Tasks have the same gray as the other icons",
            SidebarIcons::Color => "Daily Notes is red and Tasks is blue",
        }
    }

    fn of(prefs: &mut Prefs) -> &mut Self {
        &mut prefs.sidebar_icons
    }
}

pub fn sidebar_icons(cx: &App) -> SidebarIcons {
    cx.try_global::<Appearance>()
        .map_or(SidebarIcons::default(), |a| a.prefs.sidebar_icons)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowMaterial {
    #[default]
    UnderWindow,
    Sidebar,
    LiquidGlass,
}

impl Choice for WindowMaterial {
    const NAME: &'static str = "window_material";
    const ALL: &'static [Self] = &[
        WindowMaterial::UnderWindow,
        WindowMaterial::Sidebar,
        WindowMaterial::LiquidGlass,
    ];

    fn key(self) -> &'static str {
        match self {
            WindowMaterial::UnderWindow => "under_window",
            WindowMaterial::Sidebar => "sidebar",
            WindowMaterial::LiquidGlass => "liquid_glass",
        }
    }

    fn label(self) -> &'static str {
        match self {
            WindowMaterial::UnderWindow => "Under window",
            WindowMaterial::Sidebar => "Sidebar",
            WindowMaterial::LiquidGlass => "Liquid Glass",
        }
    }

    fn help(self) -> &'static str {
        match self {
            WindowMaterial::UnderWindow => "A soft blur of what is behind the window",
            WindowMaterial::Sidebar => "The material of the sidebars in macOS apps",
            WindowMaterial::LiquidGlass => {
                "Clearer glass that shows more of what is behind the window"
            }
        }
    }

    fn of(prefs: &mut Prefs) -> &mut Self {
        &mut prefs.window_material
    }

    fn offered(self) -> bool {
        self != WindowMaterial::LiquidGlass || crate::backdrop::has_glass()
    }
}

pub fn window_material(cx: &App) -> WindowMaterial {
    cx.try_global::<Appearance>()
        .map_or(WindowMaterial::default(), |a| a.prefs.window_material)
}
