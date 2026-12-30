use gpui::{div, prelude::*, px, Context, Div, SharedString};

use super::{appearance_row, card_top, radio, SettingsView};
use crate::appearance::{self, Choice};
use crate::theme::theme;

impl SettingsView {
    fn choose<C: Choice>(&mut self, choice: C, cx: &mut Context<Self>) {
        self.status = appearance::set_choice(cx, choice, &self.config_dir)
            .err()
            .map(|e| {
                format!(
                    "{} applies now, but could not save {}: {e}",
                    choice.label(),
                    appearance::FILE
                )
                .into()
            });
        cx.notify();
    }

    pub(super) fn frame_cards(&self, cx: &mut Context<Self>) -> Div {
        let material = appearance::window_material(cx);
        div()
            .flex()
            .flex_col()
            .when(cfg!(target_os = "macos"), |d| {
                d.child(self.choice_card("Window material", material, cx))
            })
            .child(self.choice_card("Sidebar icons", appearance::sidebar_icons(cx), cx))
            .child(self.choice_card("Open pages", appearance::page_cards(cx), cx))
    }

    fn choice_card<C: Choice>(
        &self,
        title: &'static str,
        current: C,
        cx: &mut Context<Self>,
    ) -> Div {
        let th = theme(cx).clone();
        let name = C::NAME.replace('_', "-");
        let offered: Vec<C> = C::ALL.iter().copied().filter(|c| c.offered()).collect();
        let current = if current.offered() {
            current
        } else {
            C::default()
        };
        let last = offered.len() - 1;
        let rows = offered.into_iter().enumerate().map(|(i, choice)| {
            let on = choice == current;
            let id = format!("{name}-{}", choice.key().replace('_', "-"));
            let selector = format!("settings-{id}");
            appearance_row(
                div()
                    .id(SharedString::from(id))
                    .debug_selector(move || selector)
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
                            .child(div().child(choice.label()))
                            .child(
                                div()
                                    .text_size(px(crate::theme::CAPTION_SIZE))
                                    .text_color(if on { th.ink_3 } else { th.muted })
                                    .child(choice.help()),
                            ),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.choose(choice, cx))),
                i == last,
                &th,
            )
            .into_any_element()
        });
        let rows: Vec<_> = rows.collect();
        div()
            .flex()
            .flex_col()
            .child(card_top(&th, title).mt_4())
            .children(rows)
    }
}
