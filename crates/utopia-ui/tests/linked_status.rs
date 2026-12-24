use gpui::{px, size, AppContext, Modifiers, TestAppContext, VisualTestContext};
use utopia_core::{BlockId, BlockKind, Command};
use utopia_store::{EditOpts, Store};
use utopia_ui::app_state::AppState;
use utopia_ui::theme::Theme;
use utopia_ui::workspace::Workspace;

#[gpui::test]
fn a_status_that_is_a_page_link_opens_the_page_and_other_statuses_stay_as_they_were(
    cx: &mut TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        utopia_ui::actions::install_keymap(cx, None);
        utopia_ui::appearance::install(cx, dir.path());
    });
    let mut store = Store::open_in_memory().unwrap();
    let published = store.create_page("Published").unwrap();
    let mut page_with = |title: &str, status: &str| {
        let page = store.create_page(title).unwrap();
        let insert = Command::InsertBlock {
            id: BlockId::new(),
            parent: None,
            after: None,
            text: format!("status:: {status}"),
            kind: BlockKind::Bullet,
        };
        store
            .execute(&page, vec![insert], EditOpts::default())
            .unwrap();
        page
    };
    let linked = page_with("Linked", "[[Published]]");
    let words = page_with("Words", "in progress");
    let several = page_with("Several", "[[Published]], [[Active]]");
    store.sync_index().unwrap();
    let app = cx.new(|_| AppState::new(store));
    let (ws, cx) = cx.add_window_view(|window, cx| Workspace::new(app, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));

    let drawn = |page: &utopia_core::PageId, cx: &mut VisualTestContext| {
        ws.update_in(cx, |w, window, cx| {
            w.open(page.clone(), None, None, false, window, cx)
        });
        cx.run_until_parked();
        (
            cx.debug_bounds("property-status").is_some(),
            cx.debug_bounds("property-status-link"),
        )
    };
    assert_eq!(drawn(&words, cx), (true, None));
    assert_eq!(drawn(&several, cx), (false, None));
    let (pill, link) = drawn(&linked, cx);
    assert!(pill);
    cx.simulate_click(link.unwrap().center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(ws.update(cx, |w, cx| w.main_page(cx)), Some(published));
}
