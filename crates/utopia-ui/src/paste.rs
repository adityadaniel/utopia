use gpui::{ClipboardEntry, ClipboardItem, Image, ImageFormat};

pub fn image_from_clipboard(item: &ClipboardItem) -> Option<&Image> {
    item.entries().iter().find_map(|e| match e {
        ClipboardEntry::Image(image) => Some(image),
        _ => None,
    })
}

pub fn pasted_image_name(now: chrono::DateTime<chrono::Local>, ext: &str) -> String {
    format!(
        "Pasted image {} at {}.{ext}",
        now.format("%Y-%m-%d"),
        now.format("%H.%M.%S")
    )
}

pub fn prepare(
    image: &Image,
    now: chrono::DateTime<chrono::Local>,
) -> Result<(String, Vec<u8>), String> {
    match image.format {
        ImageFormat::Png => Ok((pasted_image_name(now, "png"), image.bytes.clone())),
        ImageFormat::Jpeg => Ok((pasted_image_name(now, "jpg"), image.bytes.clone())),
        ImageFormat::Webp => Ok((pasted_image_name(now, "webp"), image.bytes.clone())),
        ImageFormat::Gif => Ok((pasted_image_name(now, "gif"), image.bytes.clone())),
        ImageFormat::Svg => Ok((pasted_image_name(now, "svg"), image.bytes.clone())),
        ImageFormat::Bmp | ImageFormat::Tiff => convert_to_png(&image.bytes)
            .map(|png| (pasted_image_name(now, "png"), png))
            .map_err(|e| format!("Could not read the pasted image: {e}")),
    }
}

fn convert_to_png(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let decoded = image::load_from_memory(bytes).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    decoded
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(out)
}

pub fn looks_like_image_file_name(text: &str) -> bool {
    let name = text.trim();
    if name.is_empty() || name.chars().any(char::is_whitespace) {
        return false;
    }
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "tif" | "tiff" | "bmp" | "svg" | "heic"
    )
}

#[cfg(target_os = "macos")]
pub fn clipboard_file_urls() -> Vec<std::path::PathBuf> {
    use objc::runtime::Object;
    use objc::{class, msg_send, sel, sel_impl};
    unsafe {
        let pb: *mut Object = msg_send![class!(NSPasteboard), generalPasteboard];
        if pb.is_null() {
            return Vec::new();
        }
        let classes: *mut Object = msg_send![class!(NSArray), arrayWithObject: class!(NSURL)];
        let urls: *mut Object =
            msg_send![pb, readObjectsForClasses: classes options: std::ptr::null::<Object>()];
        if urls.is_null() {
            return Vec::new();
        }
        let count: usize = msg_send![urls, count];
        let mut out = Vec::new();
        for i in 0..count {
            let url: *mut Object = msg_send![urls, objectAtIndex: i];
            if url.is_null() {
                continue;
            }
            let path: *mut Object = msg_send![url, path];
            if path.is_null() {
                continue;
            }
            let utf8: *const std::os::raw::c_char = msg_send![path, UTF8String];
            if utf8.is_null() {
                continue;
            }
            let s = std::ffi::CStr::from_ptr(utf8).to_string_lossy();
            out.push(std::path::PathBuf::from(s.into_owned()));
        }
        out
    }
}

#[cfg(not(target_os = "macos"))]
pub fn clipboard_file_urls() -> Vec<std::path::PathBuf> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at() -> chrono::DateTime<chrono::Local> {
        chrono::Local
            .with_ymd_and_hms(2026, 12, 31, 9, 41, 20)
            .single()
            .unwrap()
    }

    fn sample_rgba() -> image::RgbaImage {
        image::RgbaImage::from_pixel(2, 2, image::Rgba([200, 30, 40, 255]))
    }

    #[test]
    fn pasted_image_name_is_readable_and_safe_for_a_file_name() {
        let name = pasted_image_name(at(), "png");
        assert_eq!(name, "Pasted image 2026-12-31 at 09.41.20.png");
        for bad in ['/', '\\', ':', '*', '?', '"', '<', '>', '|'] {
            assert!(!name.contains(bad), "{bad} in {name}");
        }
    }

    #[test]
    fn image_file_names_are_recognised_for_finder_copies() {
        for good in ["shot.png", "Photo.JPG", "scan.tiff", "pic.webp"] {
            assert!(looks_like_image_file_name(good), "{good}");
        }
        for bad in ["### Summary", "notes.txt", "a b.png", "", "two\nlines.png"] {
            assert!(!looks_like_image_file_name(bad), "{bad}");
        }
    }

    #[test]
    fn png_bytes_are_kept_and_tiff_and_bmp_become_png() {
        let png = {
            let mut out = Vec::new();
            sample_rgba()
                .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
                .unwrap();
            out
        };
        let image = Image::from_bytes(ImageFormat::Png, png.clone());
        let (name, bytes) = prepare(&image, at()).unwrap();
        assert_eq!(name, "Pasted image 2026-12-31 at 09.41.20.png");
        assert_eq!(bytes, png);
        for (format, ext) in [
            (image::ImageFormat::Tiff, ImageFormat::Tiff),
            (image::ImageFormat::Bmp, ImageFormat::Bmp),
        ] {
            let mut raw = Vec::new();
            sample_rgba()
                .write_to(&mut std::io::Cursor::new(&mut raw), format)
                .unwrap();
            let (name, bytes) = prepare(&Image::from_bytes(ext, raw), at()).unwrap();
            assert_eq!(name, "Pasted image 2026-12-31 at 09.41.20.png");
            assert_eq!(
                utopia_core::attach::sniff_mime(&name, &bytes),
                "image/png",
                "{format:?}"
            );
            let decoded = image::load_from_memory(&bytes).unwrap().to_rgba8();
            assert_eq!(decoded, sample_rgba(), "{format:?}");
        }
    }

    #[test]
    fn unreadable_tiff_is_reported_not_stored_as_an_image() {
        let image = Image::from_bytes(ImageFormat::Tiff, b"not a tiff".to_vec());
        let err = prepare(&image, at()).unwrap_err();
        assert!(err.starts_with("Could not read the pasted image:"), "{err}");
    }
}
