use gpui::{div, prelude::*, px, Div, ElementId, Stateful};

use crate::icons::{icon, Icon};
use crate::theme::{Theme, RADIUS_CHIP, TODO_CHECK_SIZE, TODO_SIZE};

pub fn todo_box(
    id: impl Into<ElementId>,
    checked: bool,
    line_height: f32,
    th: &Theme,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .size(px(TODO_SIZE))
        .mt(px((line_height - TODO_SIZE) / 2.))
        .rounded(px(RADIUS_CHIP))
        .border_1()
        .border_color(if checked { th.link } else { th.line_strong })
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .when(checked, |d| {
            d.bg(th.link)
                .child(icon(Icon::Check, TODO_CHECK_SIZE, th.paper))
        })
}
