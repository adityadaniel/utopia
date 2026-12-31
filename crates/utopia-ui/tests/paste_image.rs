use chrono::NaiveDate;
use gpui::{AppContext as _, Entity, Image, ImageFormat, TestAppContext, VisualTestContext};
use utopia_core::BlockKind;
use utopia_store::Store;
use utopia_ui::actions::install_keymap;
use utopia_ui::app_state::AppState;
use utopia_ui::theme::Theme;
use utopia_ui::workspace::Workspace;

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 2).unwrap()
}

struct Harness {
    _dir: tempfile::TempDir,
    app: Entity<AppState>,
    ws: Entity<Workspace>,
}

fn setup(cx: &mut TestAppContext, vim: bool) -> (Harness, &mut VisualTestContext) {
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
        if vim {
            utopia_ui::appearance::set_vim(cx, true, std::path::Path::new("")).unwrap();
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path().join("g.utopia")).unwrap();
    store.set_today(Some(today()));
    let app = cx.new(|_| AppState::new(store));
    let app2 = app.clone();
    let (ws, cx) = cx.add_window_view(|window, cx| Workspace::new(app2, window, cx));
    ws.update_in(cx, |w, window, cx| w.open_launch_page(window, cx));
    cx.run_until_parked();
    (Harness { _dir: dir, app, ws }, cx)
}

fn png_bytes() -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(3, 2, image::Rgba([12, 180, 90, 255]));
    let mut out = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}

fn put_image(bytes: Vec<u8>, format: ImageFormat, cx: &mut VisualTestContext) {
    cx.write_to_clipboard(gpui::ClipboardItem::new_image(&Image::from_bytes(
        format, bytes,
    )));
}

fn paste_image(bytes: Vec<u8>, cx: &mut VisualTestContext) {
    put_image(bytes, ImageFormat::Png, cx);
    cx.simulate_keystrokes("cmd-v");
    cx.run_until_parked();
}

fn text_and_caret(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> (String, usize) {
    ws.update(cx, |w, cx| {
        let e = w.editor().read(cx);
        (e.field_text().to_string(), e.cursor())
    })
}

fn block_text(app: &Entity<AppState>, cx: &mut VisualTestContext) -> String {
    app.update(cx, |app, _| {
        let page = app.store.draft_daily(today()).unwrap();
        let st = app.store.page_state(&page).unwrap();
        let (id, _) = st.live_preorder().into_iter().next().unwrap();
        st.block(&id).unwrap().text.clone()
    })
}

fn pasted_markup(bytes: &[u8]) -> String {
    let hash = utopia_store::sha256_hex(bytes);
    format!("(blob:{hash})")
}

#[gpui::test]
fn pasted_png_lands_in_an_empty_block_with_its_preview(cx: &mut TestAppContext) {
    let (h, cx) = setup(cx, false);
    let (app, ws) = (h.app.clone(), h.ws.clone());
    let bytes = png_bytes();
    paste_image(bytes.clone(), cx);
    let (text, caret) = text_and_caret(&ws, cx);
    assert!(text.starts_with("![Pasted image "), "{text}");
    assert!(
        text.ends_with(&format!(".png]{}", pasted_markup(&bytes))),
        "{text}"
    );
    assert_eq!(caret, text.len());
    assert_eq!(block_text(&app, cx), text);
    let hash = utopia_store::sha256_hex(&bytes);
    assert_eq!(
        app.update(cx, |a, _| a.store.blob(&hash).unwrap()),
        Some(bytes)
    );
    let attachment = app.update(cx, |a, _| a.store.attachment(&hash).unwrap().unwrap());
    assert_eq!(attachment.mime, "image/png");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("attachment-image").is_some(),
        "preview drawn"
    );
    assert_eq!(
        app.update(cx, |a, _| {
            let page = a.store.draft_daily(today()).unwrap();
            let st = a.store.page_state(&page).unwrap();
            let (id, _) = st.live_preorder().into_iter().next().unwrap();
            st.block(&id).unwrap().kind
        }),
        BlockKind::Bullet
    );
}

#[gpui::test]
fn pasted_png_lands_in_the_middle_of_text(cx: &mut TestAppContext) {
    let (h, cx) = setup(cx, false);
    let (app, ws) = (h.app.clone(), h.ws.clone());
    cx.simulate_input("ab");
    cx.run_until_parked();
    cx.simulate_keystrokes("left");
    cx.run_until_parked();
    let bytes = png_bytes();
    paste_image(bytes.clone(), cx);
    let (text, caret) = text_and_caret(&ws, cx);
    assert!(text.starts_with("a![Pasted image "), "{text}");
    assert!(
        text.ends_with(&format!(".png]{}b", pasted_markup(&bytes))),
        "{text}"
    );
    assert_eq!(caret, text.len() - 1);
    assert_eq!(block_text(&app, cx), text);
}

#[gpui::test]
fn pasted_png_replaces_the_selection(cx: &mut TestAppContext) {
    let (h, cx) = setup(cx, false);
    let ws = h.ws.clone();
    cx.simulate_input("hello");
    cx.run_until_parked();
    cx.simulate_keystrokes("shift-left shift-left");
    cx.run_until_parked();
    let bytes = png_bytes();
    paste_image(bytes.clone(), cx);
    let (text, caret) = text_and_caret(&ws, cx);
    assert!(text.starts_with("hel![Pasted image "), "{text}");
    assert!(
        text.ends_with(&format!(".png]{}", pasted_markup(&bytes))),
        "{text}"
    );
    assert_eq!(caret, text.len());
}

#[gpui::test]
fn one_undo_removes_the_pasted_image(cx: &mut TestAppContext) {
    let (h, cx) = setup(cx, false);
    let (app, ws) = (h.app.clone(), h.ws.clone());
    cx.simulate_input("keep ");
    cx.run_until_parked();
    let bytes = png_bytes();
    paste_image(bytes.clone(), cx);
    let (with_image, _) = text_and_caret(&ws, cx);
    assert!(with_image.contains("![Pasted image "), "{with_image}");
    cx.simulate_keystrokes("cmd-z");
    cx.run_until_parked();
    assert_eq!(text_and_caret(&ws, cx).0, "keep ");
    assert_eq!(block_text(&app, cx), "keep ");
    cx.simulate_keystrokes("cmd-shift-z");
    cx.run_until_parked();
    assert_eq!(text_and_caret(&ws, cx).0, with_image);
}

#[gpui::test]
fn too_large_pasted_image_reports_the_store_error(cx: &mut TestAppContext) {
    let (h, cx) = setup(cx, false);
    let (app, ws) = (h.app.clone(), h.ws.clone());
    let huge = vec![0u8; utopia_store::MAX_BLOB_BYTES + 1];
    paste_image(huge, cx);
    assert_eq!(text_and_caret(&ws, cx), (String::new(), 0));
    let error = app
        .update(cx, |a, _| a.last_error.clone())
        .unwrap_or_default();
    assert!(error.contains("larger than 64 MB"), "{error}");
    assert_eq!(block_text(&app, cx), "");
}

#[gpui::test]
fn text_paste_still_inserts_text(cx: &mut TestAppContext) {
    let (h, cx) = setup(cx, false);
    let (app, ws) = (h.app.clone(), h.ws.clone());
    cx.simulate_input("say ");
    cx.write_to_clipboard(gpui::ClipboardItem::new_string("hello".into()));
    cx.simulate_keystrokes("cmd-v");
    cx.run_until_parked();
    assert_eq!(text_and_caret(&ws, cx).0, "say hello");
    assert_eq!(block_text(&app, cx), "say hello");
    assert!(app.update(cx, |a, _| a.last_error.clone()).is_none());
}

#[gpui::test]
fn pasted_tiff_is_converted_to_png(cx: &mut TestAppContext) {
    let (h, cx) = setup(cx, false);
    let (app, ws) = (h.app.clone(), h.ws.clone());
    let img = image::RgbaImage::from_pixel(2, 2, image::Rgba([1, 2, 3, 255]));
    let mut tiff = Vec::new();
    img.write_to(
        &mut std::io::Cursor::new(&mut tiff),
        image::ImageFormat::Tiff,
    )
    .unwrap();
    put_image(tiff, ImageFormat::Tiff, cx);
    cx.simulate_keystrokes("cmd-v");
    cx.run_until_parked();
    let (text, _) = text_and_caret(&ws, cx);
    assert!(text.starts_with("![Pasted image "), "{text}");
    assert!(text.contains(".png](blob:"), "{text}");
    let hash = text
        .split("(blob:")
        .nth(1)
        .unwrap()
        .trim_end_matches(')')
        .to_string();
    let stored = app.update(cx, |a, _| a.store.blob(&hash).unwrap().unwrap());
    assert_eq!(utopia_core::attach::sniff_mime("x", &stored), "image/png");
    let decoded = image::load_from_memory(&stored).unwrap().to_rgba8();
    assert_eq!(decoded, img);
}

#[gpui::test]
fn vim_normal_mode_p_pastes_an_image(cx: &mut TestAppContext) {
    let (h, cx) = setup(cx, true);
    let (app, ws) = (h.app.clone(), h.ws.clone());
    cx.simulate_keystrokes("i");
    cx.simulate_input("ab");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    let bytes = png_bytes();
    put_image(bytes.clone(), ImageFormat::Png, cx);
    cx.simulate_keystrokes("p");
    cx.run_until_parked();
    let (text, _) = text_and_caret(&ws, cx);
    assert!(text.starts_with("ab![Pasted image "), "{text}");
    assert!(
        text.ends_with(&format!(".png]{}", pasted_markup(&bytes))),
        "{text}"
    );
    assert_eq!(block_text(&app, cx), text);
    cx.simulate_keystrokes("u");
    cx.run_until_parked();
    assert_eq!(block_text(&app, cx), "ab");
}
