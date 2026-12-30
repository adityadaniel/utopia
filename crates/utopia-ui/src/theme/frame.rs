use gpui::{
    point, prelude::*, px, rgb, BoxShadow, ContentMask, Corners, Div, ElementId, Hsla, Stateful,
    Styled,
};

use super::{Theme, GHOST_BUTTON, RADIUS_CONTROL};
use crate::icons::{icon, Icon, ICON_SIZE};

pub const RADIUS_CARD: f32 = 12.;
pub const CARD_GAP: f32 = 8.;
pub const CARD_STEP: f32 = 4.;
pub const CARD_STEP_MAX: f32 = 48.;
pub const CARD_SHADE: f32 = 0.04;
const VEIL: f32 = 0.45;

#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub chrome: Hsla,
    pub hover: Hsla,
    pub selected: Hsla,
    pub line: Hsla,
    pub search_icon: Hsla,
    pub daily_icon: Hsla,
    pub tasks_icon: Hsla,
    pub lift: f32,
}

impl Frame {
    pub(super) fn light() -> Self {
        let ink: Hsla = rgb(0x1b1b19).into();
        Self {
            chrome: rgb(0xededee).into(),
            hover: ink.opacity(0.04),
            selected: ink.opacity(0.07),
            line: ink.opacity(0.08),
            search_icon: rgb(0x57574f).into(),
            daily_icon: rgb(0xd63c5e).into(),
            tasks_icon: rgb(0x1b7fe8).into(),
            lift: 0.40,
        }
    }

    pub(super) fn dark() -> Self {
        let ink: Hsla = rgb(0xe9e8e3).into();
        Self {
            chrome: rgb(0x1e1e20).into(),
            hover: ink.opacity(0.04),
            selected: ink.opacity(0.07),
            line: ink.opacity(0.08),
            search_icon: rgb(0xa3a29a).into(),
            daily_icon: rgb(0xf27a95).into(),
            tasks_icon: rgb(0x5aa9f8).into(),
            lift: 0.72,
        }
    }

    pub fn fill(&self, over_material: bool) -> Hsla {
        if over_material {
            self.chrome.opacity(VEIL)
        } else {
            self.chrome
        }
    }
}

const REST: [(f32, f32, f32, f32); 2] = [(0.10, 0., 1., 3.), (0.07, 0., 4., 16.)];
const CAST: [(f32, f32, f32, f32); 2] = [(0.22, -1., 0., 5.), (0.34, -6., 4., 28.)];
const CAST_REACH: f32 = 72.;
const REST_LIFT: f32 = 0.35;
const LIFT_AFTER: f32 = 90.;

fn shades(layers: [(f32, f32, f32, f32); 2], strength: f32) -> Vec<BoxShadow> {
    layers
        .map(|(opacity, x, y, blur)| BoxShadow {
            color: gpui::hsla(0., 0., 0., opacity * strength),
            offset: point(px(x), px(y)),
            blur_radius: px(blur),
            spread_radius: px(0.),
        })
        .into()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Float {
    pub below: Option<f32>,
    pub lower: f32,
    pub over: f32,
    pub hidden: f32,
    pub ends: bool,
}

pub fn float_shadow(float: Float, th: &Theme) -> impl IntoElement {
    let lift = th.frame.lift * (REST_LIFT + (1. - REST_LIFT) * (float.over / LIFT_AFTER).min(1.));
    gpui::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let round = px(RADIUS_CARD);
            let end = if float.ends { round } else { px(0.) };
            let corners = Corners {
                top_left: round,
                bottom_left: round,
                top_right: end,
                bottom_right: end,
            };
            window.paint_layer(bounds.dilate(px(CAST_REACH)), |window| {
                window.paint_shadows(bounds, corners, &shades(REST, 1. - 0.85 * float.hidden));
                let Some(below) = float.below else { return };
                let mut page = bounds;
                page.origin.x -= px(below);
                page.size.width = px(below) + round;
                page.origin.y += px(float.lower);
                page.size.height -= px(2. * float.lower);
                window.with_content_mask(Some(ContentMask { bounds: page }), |window| {
                    window.paint_shadows(bounds, corners, &shades(CAST, lift));
                });
            });
        },
    )
    .absolute()
    .size_full()
}

pub fn card<E: Styled>(el: E, fill: Hsla) -> E {
    el.bg(fill)
        .rounded(px(RADIUS_CARD))
        .shadow(shades(REST, 1.))
}

pub fn chrome_icon(id: impl Into<ElementId>, glyph: Icon, th: &Theme) -> Stateful<Div> {
    let hover = th.frame.hover;
    gpui::div()
        .id(id)
        .size(px(GHOST_BUTTON))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_CONTROL))
        .cursor_pointer()
        .hover(move |d| d.bg(hover))
        .child(icon(glyph, ICON_SIZE, th.ink_3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frame_is_opaque_without_a_material_behind_it() {
        for frame in [Frame::light(), Frame::dark()] {
            assert_eq!(frame.fill(false).a, 1.);
            assert!(frame.fill(true).a < 1.);
        }
    }
}
