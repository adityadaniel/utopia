use std::path::Path;

use gpui::App;
use serde_json::{Map, Value};

use super::{Appearance, FILE};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PageCards {
    #[default]
    Separate,
    One,
}

impl PageCards {
    pub const ALL: &'static [PageCards] = &[PageCards::Separate, PageCards::One];

    pub fn key(self) -> &'static str {
        match self {
            PageCards::Separate => "separate",
            PageCards::One => "one",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PageCards::Separate => "Separate cards",
            PageCards::One => "One card",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            PageCards::Separate => "Each page is a card that floats above the page before it",
            PageCards::One => "Open pages share one card, with a line between them",
        }
    }

    pub(super) fn take(file: &mut Map<String, Value>, warnings: &mut Vec<String>) -> Self {
        let Some(value) = file.remove("page_cards") else {
            return Self::default();
        };
        let known = value
            .as_str()
            .and_then(|s| Self::ALL.iter().copied().find(|c| c.key() == s));
        known.unwrap_or_else(|| {
            warnings.push(format!(
                "{FILE}: unknown page_cards {value}; using {}",
                Self::default().label()
            ));
            Self::default()
        })
    }
}

pub fn page_cards(cx: &App) -> PageCards {
    cx.try_global::<Appearance>()
        .map_or(PageCards::default(), |a| a.prefs.page_cards)
}

pub fn set_page_cards(cx: &mut App, cards: PageCards, config_dir: &Path) -> std::io::Result<()> {
    cx.default_global::<Appearance>().prefs.page_cards = cards;
    cx.refresh_windows();
    cx.global::<Appearance>().prefs.save(config_dir)
}

#[cfg(test)]
mod tests {
    use super::super::Prefs;
    use super::*;

    #[test]
    fn page_cards_are_read_written_and_degrade_to_separate() {
        let (p, warnings) = Prefs::from_json(r#"{"version": 1, "page_cards": "one"}"#);
        assert_eq!((p.page_cards, warnings.len()), (PageCards::One, 0));
        assert_eq!(Prefs::from_json(&p.to_json()).0.page_cards, PageCards::One);
        for bad in [r#""many""#, "3"] {
            let json = format!(r#"{{"version": 1, "page_cards": {bad}}}"#);
            let (p, warnings) = Prefs::from_json(&json);
            assert_eq!((p.page_cards, warnings.len()), (PageCards::Separate, 1));
        }
        assert_eq!(Prefs::default().page_cards, PageCards::Separate);
    }
}
