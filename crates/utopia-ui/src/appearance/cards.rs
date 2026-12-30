use gpui::App;

use super::{Appearance, Choice, Prefs};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PageCards {
    #[default]
    Separate,
    One,
}

impl Choice for PageCards {
    const NAME: &'static str = "page_cards";
    const ALL: &'static [Self] = &[PageCards::Separate, PageCards::One];

    fn key(self) -> &'static str {
        match self {
            PageCards::Separate => "separate",
            PageCards::One => "one",
        }
    }

    fn label(self) -> &'static str {
        match self {
            PageCards::Separate => "Separate cards",
            PageCards::One => "One card",
        }
    }

    fn help(self) -> &'static str {
        match self {
            PageCards::Separate => "Each page is a card that floats above the page before it",
            PageCards::One => "Open pages share one card, with a line between them",
        }
    }

    fn of(prefs: &mut Prefs) -> &mut Self {
        &mut prefs.page_cards
    }
}

pub fn page_cards(cx: &App) -> PageCards {
    cx.try_global::<Appearance>()
        .map_or(PageCards::default(), |a| a.prefs.page_cards)
}
