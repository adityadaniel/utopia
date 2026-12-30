use gpui::{px, size, AppContext as _, Modifiers, TestAppContext, VisualTestContext};
use utopia_store::Store;
use utopia_ui::actions::install_keymap;
use utopia_ui::app_state::AppState;
use utopia_ui::appearance::{self, PageCards, SidebarIcons, ViewMode, WindowMaterial};
use utopia_ui::settings::{SettingsView, Tab};
use utopia_ui::theme::{Theme, CARD_GAP, RADIUS_CARD};
use utopia_ui::workspace::Workspace;

#[gpui::test]
fn settings_switches_the_cards_the_icons_and_the_material(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().to_path_buf();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
        appearance::install(cx, &path);
        appearance::set_view_mode(cx, ViewMode::Panes).unwrap();
    });
    let mut store = Store::open_in_memory().unwrap();
    let page = store.create_page("Alpha").unwrap();
    let app = cx.new(|_| AppState::new(store));
    let main = cx.add_window(|window, cx| Workspace::new(app, window, cx));
    let settings =
        cx.add_window(move |window, cx| SettingsView::new(path, Tab::Appearance, window, cx));

    let mut w = VisualTestContext::from_window(main.into(), cx);
    w.simulate_resize(size(px(1600.), px(900.)));
    main.update(&mut w, |w, window, cx| {
        w.set_scroll_animation(false);
        w.open_launch_page(window, cx);
        w.open(page, None, None, false, window, cx);
    })
    .unwrap();
    w.run_until_parked();
    let first = w.debug_bounds("stack-card-0").unwrap();
    let second = w.debug_bounds("stack-card-1").unwrap();
    assert_eq!(
        first.right() - second.left(),
        px(RADIUS_CARD),
        "the second page lies on the edge of the first"
    );
    assert_eq!(first.bottom(), px(900. - CARD_GAP));
    assert!(w.debug_bounds("page-card").is_none());

    let mut s = VisualTestContext::from_window(settings.into(), cx);
    s.simulate_resize(size(px(1100.), px(1800.)));
    s.run_until_parked();
    let one = s.debug_bounds("settings-page-cards-one").unwrap();
    s.simulate_click(one.center(), Modifiers::default());
    s.run_until_parked();
    assert_eq!(s.update(|_, cx| appearance::page_cards(cx)), PageCards::One);
    let saved = std::fs::read_to_string(dir.path().join("settings.json")).unwrap();
    assert!(saved.contains(r#""page_cards": "one""#), "{saved}");

    let color = s.debug_bounds("settings-sidebar-icons-color").unwrap();
    s.simulate_click(color.center(), Modifiers::default());
    s.run_until_parked();
    assert_eq!(
        s.update(|_, cx| appearance::sidebar_icons(cx)),
        SidebarIcons::Color
    );
    let material = s.debug_bounds("settings-window-material-sidebar");
    assert_eq!(material.is_some(), cfg!(target_os = "macos"));
    if let Some(material) = material {
        s.simulate_click(material.center(), Modifiers::default());
        s.run_until_parked();
        assert_eq!(
            s.update(|_, cx| appearance::window_material(cx)),
            WindowMaterial::Sidebar
        );
    }
    let glass = s.debug_bounds("settings-window-material-liquid-glass");
    assert_eq!(glass.is_some(), utopia_ui::backdrop::has_glass());

    w.run_until_parked();
    let first = w.debug_bounds("stack-card-0").unwrap();
    let second = w.debug_bounds("stack-card-1").unwrap();
    let card = w.debug_bounds("page-card").unwrap();
    assert_eq!(second.left(), first.right());
    assert_eq!(card.right(), px(1600. - CARD_GAP));
    assert!(second.right() <= card.right());
}
