use std::cell::RefCell;
use std::fmt::Write;

use core_foundation::array::CFArray;
use core_foundation::attributed_string::CFMutableAttributedString;
use core_foundation::base::{CFRange, CFType, ItemRef, TCFType};
use core_foundation::dictionary::CFDictionary;
use core_foundation::number::CFNumber;
use core_foundation::string::CFString;
use core_graphics::geometry::CGAffineTransform;
use core_graphics::path::{CGPathElementRef, CGPathElementType as Kind};
use core_text::font::{self, CTFont};
use core_text::line::CTLine;
use core_text::string_attributes::kCTFontAttributeName;
use gpui::{px, svg, App, Font, Hsla, Styled, Svg, TextRun, Window};

use super::PREFIX;
use crate::appearance::{sf_variants, ui_font, UiFont};
use crate::fonts::{GEIST_SANS_FACES, IBM_PLEX_SANS_FACES};
use crate::theme::SPINE_TITLE;

const WEIGHT_AXIS: i64 = 0x7767_6874;
const PAD: f32 = 2.;
const ELLIPSIS: &str = "…";

pub(super) fn element(title: &str, room: f32, color: Hsla, window: &Window, cx: &App) -> Svg {
    let face = ui_font(cx);
    let tags = sf_variants(cx);
    let measure = |text: &str| {
        let run = TextRun {
            len: text.len(),
            font: Font {
                family: face.family().into(),
                features: face.features(&tags),
                fallbacks: None,
                weight: SPINE_TITLE.weight,
                style: Default::default(),
            },
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        window
            .text_system()
            .shape_line(text.to_string().into(), px(SPINE_TITLE.size), &[run], None)
    };
    let mut text: String = title
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let mut line = measure(&text);
    let room = (room - 2. * PAD).max(0.);
    if f32::from(line.width) > room {
        let dots = f32::from(measure(ELLIPSIS).width);
        let cut = line
            .index_for_x(px((room - dots).max(0.)))
            .unwrap_or(text.len());
        text.truncate(cut);
        text = format!("{}{ELLIPSIS}", text.trim_end());
        line = measure(&text);
    }
    let height = f32::from(line.width).ceil() + 2. * PAD;
    let path = format!("{PREFIX}{}/{}/{height}/{text}", face.key(), tags.join("+"));
    svg()
        .path(path)
        .w(px(SPINE_TITLE.line))
        .h(px(height))
        .flex_none()
        .text_color(color)
}

pub(super) fn asset(rest: &str) -> Option<Vec<u8>> {
    let mut parts = rest.splitn(4, '/');
    let face = UiFont::from_key(parts.next()?)?;
    let tags = parts.next()?;
    let height: f32 = parts.next()?.parse().ok()?;
    Some(draw(parts.next()?, &native_font(face, tags), height).into_bytes())
}

fn native_font(face: UiFont, tags: &str) -> CTFont {
    let size = f64::from(SPINE_TITLE.size);
    let system = || font::new_ui_font_for_language(font::kCTFontSystemFontType, size, None);
    let bundled = |faces: &[(&str, &[u8])]| {
        let (_, bytes) = faces.iter().find(|(name, _)| *name == "Medium")?;
        let font = font::new_from_buffer(bytes).ok()?;
        Some(font.clone_with_font_size(size))
    };
    match face {
        UiFont::IbmPlexSans => bundled(IBM_PLEX_SANS_FACES).unwrap_or_else(system),
        UiFont::Geist => bundled(GEIST_SANS_FACES).unwrap_or_else(system),
        UiFont::System => styled(system(), tags),
    }
}

fn styled(system: CTFont, tags: &str) -> CTFont {
    let axes = CFDictionary::from_CFType_pairs(&[(
        CFNumber::from(WEIGHT_AXIS).as_CFType(),
        CFNumber::from(f64::from(SPINE_TITLE.weight.0)).as_CFType(),
    )]);
    let features: Vec<CFType> = tags
        .split('+')
        .filter(|tag| !tag.is_empty())
        .map(|tag| {
            CFDictionary::from_CFType_pairs(&[
                (
                    CFString::new("CTFeatureOpenTypeTag"),
                    CFString::new(tag).as_CFType(),
                ),
                (
                    CFString::new("CTFeatureOpenTypeValue"),
                    CFNumber::from(1i32).as_CFType(),
                ),
            ])
            .as_CFType()
        })
        .collect();
    let wanted = CFDictionary::from_CFType_pairs(&[
        (
            CFString::new("NSCTFontVariationAttribute"),
            axes.as_CFType(),
        ),
        (
            CFString::new("NSCTFontFeatureSettingsAttribute"),
            CFArray::from_CFTypes(&features).as_CFType(),
        ),
    ]);
    system
        .copy_descriptor()
        .create_copy_with_attributes(wanted.to_untyped())
        .map_or(system, |d| {
            font::new_from_descriptor(&d, f64::from(SPINE_TITLE.size))
        })
}

fn draw(title: &str, base: &CTFont, height: f32) -> String {
    let width = SPINE_TITLE.line;
    let rise = (f64::from(width) - base.cap_height()) / 2.;
    let mut text = CFMutableAttributedString::new();
    text.replace_str(&CFString::new(title), CFRange::init(0, 0));
    let all = CFRange::init(0, text.char_len());
    // SAFETY: the key is a constant string that CoreText owns for the life of the process.
    let key = unsafe { kCTFontAttributeName };
    text.set_attribute(all, key, base);
    let line = CTLine::new_with_attributed_string(text.as_concrete_TypeRef());
    let shape = RefCell::new(String::new());
    for run in line.glyph_runs().iter() {
        let font = run
            .attributes()
            .and_then(|a| {
                a.find(CFString::new("NSFont"))
                    .and_then(|f: ItemRef<CFType>| f.downcast::<CTFont>())
            })
            .unwrap_or_else(|| base.clone());
        for (glyph, at) in run.glyphs().iter().zip(run.positions().iter()) {
            let turn = CGAffineTransform::new(0., 1., 1., 0., rise + at.y, f64::from(PAD) + at.x);
            if let Ok(path) = font.create_path_for_glyph(*glyph, &turn) {
                path.apply(&|e: CGPathElementRef| trace(&mut shape.borrow_mut(), &e));
            }
        }
    }
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}"><path d="{}"/></svg>"#,
        shape.into_inner()
    )
}

fn trace(out: &mut String, element: &CGPathElementRef) {
    out.push(match element.element_type {
        Kind::MoveToPoint => 'M',
        Kind::AddLineToPoint => 'L',
        Kind::AddQuadCurveToPoint => 'Q',
        Kind::AddCurveToPoint => 'C',
        Kind::CloseSubpath => 'Z',
    });
    for p in element.points() {
        let _ = write!(out, "{:.3} {:.3} ", p.x, p.y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape(path: &str) -> String {
        let svg = String::from_utf8(asset(path).unwrap()).unwrap();
        svg.split_once("d=\"")
            .unwrap()
            .1
            .split_once('"')
            .unwrap()
            .0
            .into()
    }

    #[test]
    fn a_title_is_drawn_from_the_top_down_in_each_font() {
        for face in UiFont::ALL {
            let points: Vec<f32> = shape(&format!("{}//80/Atlas", face.key()))
                .split(|c: char| c.is_alphabetic() || c == ' ')
                .filter_map(|n| n.parse().ok())
                .collect();
            let across = points.iter().step_by(2).copied();
            let down = points.iter().skip(1).step_by(2).copied();
            assert!(
                across
                    .clone()
                    .all(|x| (0. ..=SPINE_TITLE.line).contains(&x)),
                "{face:?}"
            );
            assert!(across.fold(0f32, f32::max) > 10., "{face:?}");
            assert!(down.fold(0f32, f32::max) > 25., "{face:?}");
        }
    }

    #[test]
    fn the_letter_shapes_follow_the_font_settings() {
        assert_ne!(shape("system//40/a"), shape("system/cv07/40/a"));
        assert_ne!(shape("system//40/a"), shape("geist//40/a"));
    }

    #[test]
    fn a_title_with_a_slash_or_another_script_is_drawn() {
        assert_ne!(
            shape("system//90/templates/a"),
            shape("system//90/templates")
        );
        assert!(shape("system//40/日記").len() > 100);
        assert!(shape("system//40/").is_empty());
        assert!(asset("other//40/a").is_none());
    }
}
