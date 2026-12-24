use std::path::Path;

use gpui::{AppContext, TestAppContext};
use utopia_store::Store;
use utopia_ui::app_state::AppState;

fn write(root: &Path, name: &str, text: &str) {
    std::fs::write(root.join(name), text).unwrap();
}

#[gpui::test]
fn mi_2_the_app_imports_a_folder_and_says_how_many_pages(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    for i in 0..40 {
        write(
            dir.path(),
            &format!("Note {i}.md"),
            "one [[Note 1]]\n- two\n",
        );
    }
    let mut store = Store::open_in_memory().unwrap();
    let mine = store.create_page("Note 3").unwrap();
    let app = cx.new(|_| AppState::new(store));
    app.update(cx, |app, cx| {
        app.import_folder(dir.path().to_path_buf(), cx);
        app.import_folder(dir.path().to_path_buf(), cx);
        assert_eq!(app.notice.as_deref(), Some("An import is already running"));
    });
    cx.run_until_parked();
    app.update(cx, |app, _| {
        let said = format!("Imported 40 pages from {}", dir.path().display());
        assert_eq!(app.notice, Some(said));
        assert_eq!(app.last_error, None);
        assert_eq!(app.store.page_state(&mine).unwrap().live_count(), 2);
        assert!(app.store.doctor().unwrap().is_ok());
    });
}

#[gpui::test]
fn mi_2_a_folder_that_cannot_be_read_is_an_error_and_the_next_import_works(
    cx: &mut TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    let app = cx.new(|_| AppState::new(Store::open_in_memory().unwrap()));
    app.update(cx, |app, cx| {
        app.import_folder(dir.path().join("nowhere"), cx)
    });
    cx.run_until_parked();
    app.update(cx, |app, cx| {
        assert!(app.last_error.is_some());
        assert_eq!(app.notice, None);
        write(dir.path(), "A.md", "text\n\n![[gone.png]]\n");
        app.import_folder(dir.path().to_path_buf(), cx);
    });
    cx.run_until_parked();
    app.update(cx, |app, _| {
        let notice = app.notice.clone().unwrap();
        assert!(notice.starts_with("Imported 1 page from "), "{notice}");
        assert!(notice.contains("A.md: the file gone.png"), "{notice}");
    });
}
