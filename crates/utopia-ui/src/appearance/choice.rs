use std::path::Path;

use gpui::App;
use serde_json::{Map, Value};

use super::{Appearance, Prefs, FILE};

pub trait Choice: Copy + Default + PartialEq + 'static {
    const NAME: &'static str;
    const ALL: &'static [Self];

    fn key(self) -> &'static str;
    fn label(self) -> &'static str;
    fn help(self) -> &'static str;
    fn of(prefs: &mut Prefs) -> &mut Self;

    fn offered(self) -> bool {
        true
    }
}

pub(super) fn take<C: Choice>(file: &mut Map<String, Value>, warnings: &mut Vec<String>) -> C {
    let Some(value) = file.remove(C::NAME) else {
        return C::default();
    };
    let known = value
        .as_str()
        .and_then(|s| C::ALL.iter().copied().find(|c| c.key() == s));
    known.unwrap_or_else(|| {
        warnings.push(format!(
            "{FILE}: unknown {} {value}; using {}",
            C::NAME,
            C::default().label()
        ));
        C::default()
    })
}

pub fn set_choice<C: Choice>(cx: &mut App, choice: C, config_dir: &Path) -> std::io::Result<()> {
    *C::of(&mut cx.default_global::<Appearance>().prefs) = choice;
    cx.refresh_windows();
    cx.global::<Appearance>().prefs.save(config_dir)
}

#[cfg(test)]
mod tests {
    use super::super::{PageCards, SidebarIcons, WindowMaterial};
    use super::*;

    fn round_trip<C: Choice + std::fmt::Debug>() {
        for &choice in C::ALL {
            let mut prefs = Prefs::default();
            *C::of(&mut prefs) = choice;
            let (mut read, warnings) = Prefs::from_json(&prefs.to_json());
            assert_eq!((*C::of(&mut read), warnings.len()), (choice, 0));
        }
        for bad in [r#""many""#, "3"] {
            let json = format!(r#"{{"version": 1, "{}": {bad}}}"#, C::NAME);
            let (mut read, warnings) = Prefs::from_json(&json);
            assert_eq!((*C::of(&mut read), warnings.len()), (C::default(), 1));
        }
    }

    #[test]
    fn choices_are_read_written_and_degrade_to_the_default() {
        round_trip::<PageCards>();
        round_trip::<SidebarIcons>();
        round_trip::<WindowMaterial>();
    }

    #[test]
    fn the_defaults_are_the_values_the_owner_chose() {
        let prefs = Prefs::default();
        assert_eq!(prefs.page_cards, PageCards::Separate);
        assert_eq!(prefs.sidebar_icons, SidebarIcons::Gray);
        assert_eq!(prefs.window_material, WindowMaterial::UnderWindow);
    }
}
