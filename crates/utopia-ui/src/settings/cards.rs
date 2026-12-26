use gpui::{div, prelude::*, px, Context, Div, SharedString};

use super::{appearance_row, card_top, radio, SettingsView};
use crate::appearance::{self, PageCards};
use crate::theme::theme;

impl SettingsView {
    pub fn choose_page_cards(&mut self, cards: PageCards, cx: &mut Context<Self>) {
        self.status = appearance::set_page_cards(cx, cards, &self.config_dir)
            .err()
            .map(|e| {
                format!(
                    "{} applies now, but could not save {}: {e}",
                    cards.label(),
                    appearance::FILE
                )
                .into()
            });
        cx.notify();
    }

    pub(super) fn page_cards_rows(&self, cx: &mut Context<Self>) -> Div {
        let th = theme(cx).clone();
        let current = appearance::page_cards(cx);
        let last = PageCards::ALL.len() - 1;
        let rows = PageCards::ALL.iter().enumerate().map(|(i, &cards)| {
            let on = cards == current;
            appearance_row(
                div()
                    .id(SharedString::from(format!("page-cards-{}", cards.key())))
                    .debug_selector(move || format!("settings-page-cards-{}", cards.key()))
                    .flex()
                    .items_center()
                    .gap_3()
                    .when(on, |x| x.bg(th.line_soft))
                    .cursor_pointer()
                    .hover(|x| x.bg(th.hover))
                    .child(radio(on, &th))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .child(div().child(cards.label()))
                            .child(
                                div()
                                    .text_size(px(crate::theme::CAPTION_SIZE))
                                    .text_color(if on { th.ink_3 } else { th.muted })
                                    .child(cards.help()),
                            ),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.choose_page_cards(cards, cx))),
                i == last,
                &th,
            )
            .into_any_element()
        });
        let rows: Vec<_> = rows.collect();
        div()
            .flex()
            .flex_col()
            .child(card_top(&th, "Open pages").mt_4())
            .children(rows)
    }
}
