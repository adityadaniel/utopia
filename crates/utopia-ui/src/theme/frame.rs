use gpui::{point, prelude::*, px, rgb, BoxShadow, Div, ElementId, Hsla, Stateful, Styled};

use super::{Theme, GHOST_BUTTON, RADIUS_CONTROL};
use crate::icons::{icon, Icon, ICON_SIZE};

pub const RADIUS_CARD: f32 = 12.;
pub const CARD_GAP: f32 = 8.;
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
    pub page_icons: [Hsla; 6],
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
            page_icons: [0x7a55d6, 0x0e8c99, 0xc97f00, 0x23915a, 0x1b7fe8, 0xd63c5e]
                .map(|c| rgb(c).into()),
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
            page_icons: [0xa98bf2, 0x4cc3cf, 0xf2b63c, 0x55c48a, 0x5aa9f8, 0xf27a95]
                .map(|c| rgb(c).into()),
        }
    }

    pub fn fill(&self, over_material: bool) -> Hsla {
        if over_material {
            self.chrome.opacity(VEIL)
        } else {
            self.chrome
        }
    }

    pub fn page_icon(&self, page_id: &str) -> Hsla {
        let sum = page_id
            .bytes()
            .fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b.into()));
        self.page_icons[sum as usize % self.page_icons.len()]
    }
}

pub fn card<E: Styled>(el: E, fill: Hsla) -> E {
    let shade = |opacity, y, blur| BoxShadow {
        color: gpui::hsla(0., 0., 0., opacity),
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(0.),
    };
    el.bg(fill)
        .rounded(px(RADIUS_CARD))
        .shadow(vec![shade(0.10, 1., 3.), shade(0.07, 4., 16.)])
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
    fn a_page_keeps_its_icon_color_and_pages_differ() {
        let frame = Frame::light();
        assert_eq!(frame.page_icon("page-a"), frame.page_icon("page-a"));
        let used: std::collections::HashSet<u32> = (0..40)
            .map(|i| u32::from(gpui::Rgba::from(frame.page_icon(&format!("page-{i}")))))
            .collect();
        assert_eq!(used.len(), frame.page_icons.len());
    }

    #[test]
    fn the_frame_is_opaque_without_a_material_behind_it() {
        for frame in [Frame::light(), Frame::dark()] {
            assert_eq!(frame.fill(false).a, 1.);
            assert!(frame.fill(true).a < 1.);
        }
    }
}
