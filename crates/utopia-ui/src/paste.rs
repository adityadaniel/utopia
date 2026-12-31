use gpui::{ClipboardEntry, ClipboardItem, Image, ImageFormat};
use unicode_normalization::UnicodeNormalization;

pub fn image_from_clipboard(item: &ClipboardItem) -> Option<&Image> {
    item.entries().iter().find_map(|e| match e {
        ClipboardEntry::Image(image) => Some(image),
        _ => None,
    })
}

pub fn clipboard_image(
    item: &ClipboardItem,
    now: chrono::DateTime<chrono::Local>,
) -> Result<Option<(String, Vec<u8>)>, String> {
    match image_from_clipboard(item) {
        Some(image) => prepare(image, now).map(Some),
        None => Ok(None),
    }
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
    if name.is_empty() || name.contains(['\n', '\r']) {
        return false;
    }
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "tif" | "tiff" | "bmp" | "svg" | "heic"
    )
}

pub fn same_file_name(a: &str, b: &str) -> bool {
    a.nfc().eq(b.nfc())
}

pub fn matching_file_urls(urls: &[std::path::PathBuf], text: &str) -> Vec<std::path::PathBuf> {
    let name = text.trim();
    urls.iter()
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| same_file_name(&n.to_string_lossy(), name))
        })
        .cloned()
        .collect()
}

#[cfg(target_os = "macos")]
mod pasteboard {
    use objc::runtime::Object;
    use objc::{class, msg_send, sel, sel_impl};

    pub struct Pasteboard(*mut Object);

    impl Pasteboard {
        pub fn general() -> Self {
            unsafe {
                let pb: *mut Object = msg_send![class!(NSPasteboard), generalPasteboard];
                Self(pb)
            }
        }

        #[cfg(test)]
        pub fn named(name: &str) -> Self {
            unsafe {
                let pb: *mut Object =
                    msg_send![class!(NSPasteboard), pasteboardWithName: ns_string(name)];
                Self(pb)
            }
        }

        pub fn file_urls(&self) -> Vec<std::path::PathBuf> {
            if self.0.is_null() {
                return Vec::new();
            }
            unsafe {
                let classes: *mut Object =
                    msg_send![class!(NSArray), arrayWithObject: class!(NSURL)];
                let urls: *mut Object = msg_send![
                    self.0,
                    readObjectsForClasses: classes
                    options: std::ptr::null::<Object>()
                ];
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
                    let is_file: bool = msg_send![url, isFileURL];
                    if !is_file {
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

        #[cfg(test)]
        pub fn write_file_url(&self, path: &std::path::Path) -> bool {
            unsafe {
                let c =
                    std::ffi::CString::new(path.to_string_lossy().as_bytes()).unwrap_or_default();
                let url: *mut Object =
                    msg_send![class!(NSURL), fileURLWithPath: ns_string_from(&c)];
                self.write_url_object(url)
            }
        }

        #[cfg(test)]
        pub fn write_url(&self, url: &str) -> bool {
            unsafe {
                let nsurl: *mut Object = msg_send![class!(NSURL), URLWithString: ns_string(url)];
                self.write_url_object(nsurl)
            }
        }

        #[cfg(test)]
        fn write_url_object(&self, url: *mut Object) -> bool {
            if url.is_null() {
                return false;
            }
            unsafe {
                let array: *mut Object = msg_send![class!(NSArray), arrayWithObject: url];
                let _: bool = msg_send![self.0, clearContents];
                let ok: bool = msg_send![self.0, writeObjects: array];
                ok
            }
        }
    }

    #[cfg(test)]
    unsafe fn ns_string_from(c: &std::ffi::CStr) -> *mut Object {
        msg_send![class!(NSString), stringWithUTF8String: c.as_ptr()]
    }

    #[cfg(test)]
    unsafe fn ns_string(s: &str) -> *mut Object {
        let c = std::ffi::CString::new(s).unwrap_or_default();
        ns_string_from(&c)
    }
}

#[cfg(target_os = "macos")]
pub fn clipboard_file_urls() -> Vec<std::path::PathBuf> {
    pasteboard::Pasteboard::general().file_urls()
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
        for good in [
            "shot.png",
            "Photo.JPG",
            "scan.tiff",
            "pic.webp",
            "Screenshot 2026-12-31 at 09.41.20.png",
        ] {
            assert!(looks_like_image_file_name(good), "{good}");
        }
        for bad in [
            "### Summary",
            "notes.txt",
            "",
            "two\nlines.png",
            "two\rlines.png",
        ] {
            assert!(!looks_like_image_file_name(bad), "{bad}");
        }
    }

    #[test]
    fn composed_and_decomposed_names_match() {
        let composed = "Caf\u{e9} 1.png";
        let decomposed = "Cafe\u{301} 1.png";
        assert_ne!(composed, decomposed);
        assert!(same_file_name(composed, decomposed));
        assert!(same_file_name(
            "Screenshot 2026-12-31 at 09.41.20.png",
            "Screenshot 2026-12-31 at 09.41.20.png"
        ));
        assert!(!same_file_name("a.png", "b.png"));
    }

    #[test]
    fn finder_screenshot_names_with_spaces_and_unicode_forms_match() {
        let urls = vec![std::path::PathBuf::from(
            "/tmp/Screenshot 2026-12-31 at 09.41.20.png",
        )];
        assert_eq!(
            matching_file_urls(&urls, "Screenshot 2026-12-31 at 09.41.20.png"),
            urls
        );
        assert!(matching_file_urls(&urls, "other.png").is_empty());
        let decomposed = vec![std::path::PathBuf::from("/tmp/Cafe\u{301}.png")];
        assert_eq!(
            matching_file_urls(&decomposed, "Caf\u{e9}.png").len(),
            1,
            "composed text matches a decomposed file name"
        );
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

    #[test]
    fn clipboard_image_reads_only_image_entries() {
        let png = {
            let mut out = Vec::new();
            sample_rgba()
                .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
                .unwrap();
            out
        };
        let item = ClipboardItem::new_image(&Image::from_bytes(ImageFormat::Png, png.clone()));
        let (name, bytes) = clipboard_image(&item, at()).unwrap().unwrap();
        assert_eq!(name, "Pasted image 2026-12-31 at 09.41.20.png");
        assert_eq!(bytes, png);
        let text = ClipboardItem::new_string("hello".into());
        assert!(clipboard_image(&text, at()).unwrap().is_none());
        let bad = ClipboardItem::new_image(&Image::from_bytes(ImageFormat::Tiff, b"bad".to_vec()));
        assert!(clipboard_image(&bad, at()).is_err());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_private_pasteboard_gives_only_file_urls() {
        let pb = pasteboard::Pasteboard::named("utopia.paste.test.file-urls");
        assert!(pb.write_url("https://example.com/etc/hosts"));
        assert!(
            pb.file_urls().is_empty(),
            "a web URL is not a file URL and must not become /etc/hosts"
        );
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Screenshot 2026-12-31 at 09.41.20.png");
        std::fs::write(&file, b"x").unwrap();
        assert!(pb.write_file_url(&file));
        assert_eq!(pb.file_urls(), vec![file]);
    }
}
