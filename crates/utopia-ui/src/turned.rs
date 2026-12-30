use std::borrow::Cow;

use gpui::{App, Hsla, IntoElement, Window};

#[cfg(target_os = "macos")]
mod outline;

pub const PREFIX: &str = "turned/";

pub fn asset(path: &str) -> Option<Cow<'static, [u8]>> {
    let rest = path.strip_prefix(PREFIX)?;
    #[cfg(target_os = "macos")]
    return outline::asset(rest).map(Cow::Owned);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = rest;
        None
    }
}

#[cfg(target_os = "macos")]
pub fn turned(
    title: &str,
    room: f32,
    color: Hsla,
    window: &Window,
    cx: &App,
) -> impl IntoElement + use<> {
    outline::element(title, room, color, window, cx)
}

#[cfg(not(target_os = "macos"))]
pub fn turned(
    title: &str,
    room: f32,
    color: Hsla,
    _: &Window,
    _: &App,
) -> impl IntoElement + use<> {
    use crate::theme::SPINE_TITLE;
    use gpui::{div, prelude::*, px};
    use unicode_segmentation::UnicodeSegmentation;
    let fits = (room / SPINE_TITLE.line).max(0.) as usize;
    div()
        .flex()
        .flex_col()
        .items_center()
        .text_size(px(SPINE_TITLE.size))
        .line_height(px(SPINE_TITLE.line))
        .font_weight(SPINE_TITLE.weight)
        .text_color(color)
        .children(title.graphemes(true).take(fits).map(|g| {
            div()
                .min_h(px(SPINE_TITLE.line / 2.))
                .child(g.trim().to_string())
        }))
}
