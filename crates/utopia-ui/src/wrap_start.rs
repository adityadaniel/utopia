use gpui::{point, Pixels, Point, TextLayout};

pub(crate) fn run_start(layout: &TextLayout, ix: usize, left: Pixels) -> Option<Point<Pixels>> {
    let start = layout.position_for_index(ix)?;
    let inside = layout.position_for_index(ix + 1).unwrap_or(start);
    Some(first_glyph(start, inside, left, layout.line_height()))
}

fn first_glyph(
    start: Point<Pixels>,
    inside: Point<Pixels>,
    left: Pixels,
    line_height: Pixels,
) -> Point<Pixels> {
    if inside.y > start.y {
        point(left, start.y + line_height)
    } else {
        start
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::px;

    #[test]
    fn a_run_that_opens_a_line_does_not_start_at_the_end_of_the_line_before() {
        let end_of_line_before = point(px(300.), px(10.));
        let inside = point(px(28.), px(34.));
        assert_eq!(
            first_glyph(end_of_line_before, inside, px(20.), px(24.)),
            point(px(20.), px(34.))
        );
    }

    #[test]
    fn a_run_in_the_middle_of_a_line_starts_where_it_is() {
        let start = point(px(80.), px(10.));
        let inside = point(px(88.), px(10.));
        assert_eq!(first_glyph(start, inside, px(20.), px(24.)), start);
    }
}
