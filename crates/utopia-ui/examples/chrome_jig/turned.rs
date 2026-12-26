use std::borrow::Cow;
use std::cell::RefCell;
use std::fmt::Write;

use core_foundation::attributed_string::CFMutableAttributedString;
use core_foundation::base::{CFRange, CFType, TCFType};
use core_foundation::dictionary::CFDictionary;
use core_foundation::number::CFNumber;
use core_foundation::string::CFString;
use core_graphics::geometry::CGAffineTransform;
use core_graphics::path::{CGPathElementRef, CGPathElementType as Kind};
use core_text::font::{self, CTFont};
use core_text::line::CTLine;
use core_text::string_attributes::kCTFontAttributeName;
use gpui::{
    font as ui_font, prelude::*, px, svg, AssetSource, FontWeight, Hsla, Result, SharedString, Svg,
    TextRun, Window,
};
use utopia_ui::icons::Icons;

const PREFIX: &str = "turned/";
const LINE: f32 = 18.;
const SIZE: f64 = 13.;
const WEIGHT_AXIS: i64 = 0x7767_6874;

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let Some((height, title)) = path
            .strip_prefix(PREFIX)
            .and_then(|rest| rest.split_once('/'))
        else {
            return Icons.load(path);
        };
        Ok(Some(Cow::Owned(draw(title, height).into_bytes())))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Icons.list(path)
    }
}

pub fn turned(title: &str, color: Hsla, window: &Window) -> Svg {
    let run = TextRun {
        len: title.len(),
        font: gpui::Font {
            weight: FontWeight::MEDIUM,
            ..ui_font(".SystemUIFont")
        },
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line =
        window
            .text_system()
            .shape_line(title.to_string().into(), px(SIZE as f32), &[run], None);
    let height = f32::from(line.width).ceil() + 4.;
    svg()
        .path(format!("{PREFIX}{height}/{title}"))
        .w(px(LINE))
        .h(px(height))
        .flex_none()
        .text_color(color)
}

fn medium() -> CTFont {
    let system = font::new_ui_font_for_language(font::kCTFontSystemFontType, SIZE, None);
    let axes = CFDictionary::from_CFType_pairs(&[(
        CFNumber::from(WEIGHT_AXIS).as_CFType(),
        CFNumber::from(510i64).as_CFType(),
    )]);
    let wanted = CFDictionary::from_CFType_pairs(&[(
        CFString::new("NSCTFontVariationAttribute"),
        axes.as_CFType(),
    )]);
    system
        .copy_descriptor()
        .create_copy_with_attributes(wanted.to_untyped())
        .map_or(system, |d| font::new_from_descriptor(&d, SIZE))
}

fn draw(title: &str, height: &str) -> String {
    let base = medium();
    let rise = (f64::from(LINE) - base.cap_height()) / 2.;
    let mut text = CFMutableAttributedString::new();
    text.replace_str(&CFString::new(title), CFRange::init(0, 0));
    let all = CFRange::init(0, text.char_len());
    let key = unsafe { kCTFontAttributeName };
    text.set_attribute(all, key, &base);
    let line = CTLine::new_with_attributed_string(text.as_concrete_TypeRef());
    let shape = RefCell::new(String::new());
    for run in line.glyph_runs().iter() {
        let font = run
            .attributes()
            .and_then(|a| {
                a.find(CFString::new("NSFont"))
                    .and_then(|f: core_foundation::base::ItemRef<CFType>| f.downcast::<CTFont>())
            })
            .unwrap_or_else(|| base.clone());
        for (glyph, at) in run.glyphs().iter().zip(run.positions().iter()) {
            let turn = CGAffineTransform::new(0., 1., 1., 0., rise + at.y, 2. + at.x);
            let Ok(path) = font.create_path_for_glyph(*glyph, &turn) else {
                continue;
            };
            let add = |e: CGPathElementRef| {
                let mut out = shape.borrow_mut();
                out.push(match e.element_type {
                    Kind::MoveToPoint => 'M',
                    Kind::AddLineToPoint => 'L',
                    Kind::AddQuadCurveToPoint => 'Q',
                    Kind::AddCurveToPoint => 'C',
                    Kind::CloseSubpath => 'Z',
                });
                for p in e.points() {
                    let _ = write!(out, "{:.3} {:.3} ", p.x, p.y);
                }
            };
            path.apply(&add);
        }
    }
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{LINE}" height="{height}" viewBox="0 0 {LINE} {height}"><path d="{}"/></svg>"#,
        shape.into_inner()
    )
}
