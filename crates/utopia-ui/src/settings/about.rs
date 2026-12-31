use gpui::{prelude::*, Context};

use super::{card, card_row, card_title, fact_row, pane, SettingsView};
use crate::appearance;
use crate::theme::theme;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const COMMIT: &str = env!("UTOPIA_GIT_COMMIT");

impl SettingsView {
    pub(super) fn render_about(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let th = theme(cx).clone();
        let density = appearance::density(cx);
        let card = card(&th)
            .debug_selector(|| "settings-about".into())
            .child(card_title(&th, "Utopia"))
            .child(card_row(
                fact_row("Version", VERSION.to_string(), &th)
                    .debug_selector(|| "settings-about-version".into()),
                0,
                &th,
                density,
            ))
            .child(card_row(
                fact_row("Latest commit", COMMIT.to_string(), &th)
                    .debug_selector(|| "settings-about-commit".into()),
                1,
                &th,
                density,
            ));
        pane("settings-about-pane", "settings-about-pane").child(card)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn about_names_the_crate_version_and_a_commit() {
        assert_eq!(VERSION, env!("CARGO_PKG_VERSION"));
        assert!(!COMMIT.is_empty());
    }
}
