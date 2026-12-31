//! The Settings keybinding editor (§9.1), driven through GPUI's headless test platform.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{px, size, AppContext as _, TestAppContext};
use utopia_api::{Access, Level};
use utopia_mcp::SetupClient;
use utopia_ui::actions::{active_keys, doc, install_keymap, platform_keys, Overrides, Quit};
use utopia_ui::assistants::{AssistantsHandle, AssistantsSetup, Bridge, Request};
use utopia_ui::settings::{SettingsView, Tab};
use utopia_ui::theme::Theme;

fn keymap_json(dir: &std::path::Path) -> Option<String> {
    std::fs::read_to_string(dir.join("keymap.json")).ok()
}

/// Rebinding writes `keymap.json`, and only for the action that changed.
#[gpui::test]
fn rebinding_is_applied_and_saved(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let path = dir.path().to_path_buf();
    let (view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Keybindings, window, cx));

    assert!(keymap_json(dir.path()).is_none(), "nothing saved yet");
    let today = doc("GoToday").unwrap();
    view.update_in(cx, |v, window, cx| v.start_capture(today, window, cx));
    assert_eq!(
        view.update(cx, |v, _| v.capturing().map(|d| d.action)),
        Some("GoToday")
    );

    cx.simulate_keystrokes("cmd-alt-t");
    cx.run_until_parked();

    view.update(cx, |v, _| {
        assert!(v.capturing().is_none(), "capture ends on the first key");
        assert_eq!(
            v.overrides().keys_for(today),
            "alt-cmd-t",
            "gpui canonical order"
        );
        // Untouched actions are not written down, so later default changes still reach you.
        assert_eq!(v.overrides().len(), 1);
    });
    let saved = keymap_json(dir.path()).expect("keymap.json written");
    assert!(
        saved.contains("GoToday") && saved.contains("alt-cmd-t"),
        "{saved}"
    );
    assert!(
        !saved.contains("GoYesterday"),
        "only the changed action: {saved}"
    );

    // And it survives a reload.
    let (back, warnings) = Overrides::from_json(&saved);
    assert!(warnings.is_empty());
    assert_eq!(back.keys_for(today), "alt-cmd-t");
}

/// Escape leaves the binding alone rather than binding Escape to it.
#[gpui::test]
fn escape_cancels_capture(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let path = dir.path().to_path_buf();
    let (view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Keybindings, window, cx));

    let today = doc("GoToday").unwrap();
    view.update_in(cx, |v, window, cx| v.start_capture(today, window, cx));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    view.update(cx, |v, _| {
        assert!(v.capturing().is_none());
        assert!(v.overrides().is_empty(), "nothing was rebound");
        assert_eq!(v.overrides().keys_for(today), platform_keys("cmd-shift-t"));
    });
    assert!(keymap_json(dir.path()).is_none(), "nothing to save");
}

/// `settings-key-capture.md`, issue 2: a recording belongs to the Settings window. Clicking
/// into the filter field used to leave it running: the chip kept saying "Press keys…" and
/// the interceptor swallowed the Escape meant for the field (issue 5).
#[gpui::test]
fn clicking_into_the_filter_ends_the_capture(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let path = dir.path().to_path_buf();
    let (view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Keybindings, window, cx));
    cx.simulate_resize(size(px(1100.), px(760.)));
    cx.run_until_parked();

    // Focus events only reach a listener while the window is active (as it is in the app,
    // where Settings is the front window).
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();

    let chip = cx
        .debug_bounds("settings-chip-GoToday")
        .expect("the key chip is the control");
    cx.simulate_click(chip.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |v, _| v.capturing().map(|d| d.action)),
        Some("GoToday"),
        "clicking the chip starts recording"
    );

    let field = cx
        .debug_bounds("settings-search")
        .expect("the filter field");
    cx.simulate_click(field.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    view.read_with(cx, |v, _| {
        assert!(
            v.capturing().is_none(),
            "focus moving into another control ends the recording"
        );
        assert!(v.overrides().is_empty(), "nothing was rebound");
        assert_eq!(v.status(), Some("Capture cancelled."));
    });

    // And the field's own Escape works again instead of being swallowed.
    cx.simulate_input("zoom");
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.query().to_string()), "zoom");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |v, _| v.query().to_string()),
        "",
        "escape reaches the field again"
    );
    assert!(keymap_json(dir.path()).is_none(), "nothing to save");
}

/// `settings-key-capture.md`, issue 2: Cmd+Tab (or clicking the main window) deactivates the
/// Settings window. The recording must not outlive it, or coming back shows a chip waiting
/// for keys pressed somewhere else.
#[gpui::test]
fn leaving_the_window_ends_the_capture(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let path = dir.path().to_path_buf();
    let (view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Keybindings, window, cx));
    cx.run_until_parked();

    let today = doc("GoToday").unwrap();
    view.update_in(cx, |v, window, cx| {
        window.activate_window();
        v.start_capture(today, window, cx);
    });
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |v, _| v.capturing().map(|d| d.action)),
        Some("GoToday")
    );

    cx.deactivate_window();
    cx.run_until_parked();
    view.read_with(cx, |v, _| {
        assert!(
            v.capturing().is_none(),
            "the recording ends when the window loses the keyboard"
        );
        assert!(v.overrides().is_empty(), "nothing was rebound");
        assert_eq!(v.status(), Some("Capture cancelled."));
    });
    assert!(keymap_json(dir.path()).is_none(), "nothing to save");
}

/// `settings-key-capture.md`, issue 3: Escape means "back out" whatever modifiers are held.
/// A modified Escape used to be treated as a chord, so the action was quietly bound to a
/// combination that reads to the user as a cancel — and nothing in the app answers to it.
#[gpui::test]
fn escape_cancels_capture_with_modifiers_too(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let path = dir.path().to_path_buf();
    let (view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Keybindings, window, cx));

    let today = doc("GoToday").unwrap();
    for chord in ["escape", "shift-escape", "cmd-escape", "alt-shift-escape"] {
        view.update_in(cx, |v, window, cx| v.start_capture(today, window, cx));
        cx.simulate_keystrokes(chord);
        cx.run_until_parked();
        view.update(cx, |v, _| {
            assert!(v.capturing().is_none(), "{chord} ends the capture");
            assert!(
                v.overrides().is_empty(),
                "{chord} must not become a binding"
            );
            assert_eq!(v.overrides().keys_for(today), platform_keys("cmd-shift-t"));
            assert_eq!(v.status(), Some("Left unchanged."), "{chord} says so");
        });
    }
    assert!(keymap_json(dir.path()).is_none(), "nothing to save");
}

/// The keys being recorded must not also fire their own action. Rebinding onto Cmd+Q would
/// otherwise quit the app in the middle of the edit.
#[gpui::test]
fn capturing_swallows_the_keystroke(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let quit = std::rc::Rc::new(std::cell::Cell::new(false));
    let q = quit.clone();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
        cx.on_action(move |_: &Quit, _| q.set(true));
    });
    let path = dir.path().to_path_buf();
    let (view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Keybindings, window, cx));

    // Cmd+Q really is bound to Quit here: it fires when we are not capturing.
    cx.simulate_keystrokes("cmd-q");
    cx.run_until_parked();
    assert!(quit.get(), "Cmd+Q quits when nothing is being captured");
    quit.set(false);

    let today = doc("GoToday").unwrap();
    view.update_in(cx, |v, window, cx| v.start_capture(today, window, cx));
    cx.simulate_keystrokes("cmd-q");
    cx.run_until_parked();

    assert!(
        !quit.get(),
        "the recorded keystroke must not also run its action"
    );
    view.update(cx, |v, _| {
        assert_eq!(v.overrides().keys_for(today), "cmd-q", "Cmd+Q was recorded");
    });
}

/// Rebinding onto keys another action already uses is allowed, but said out loud.
#[gpui::test]
fn a_clash_is_reported(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let path = dir.path().to_path_buf();
    let (view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Keybindings, window, cx));

    let today = doc("GoToday").unwrap();
    view.update_in(cx, |v, window, cx| v.start_capture(today, window, cx));
    cx.simulate_keystrokes(&platform_keys("cmd-shift-y"));
    cx.run_until_parked();

    view.update(cx, |v, _| {
        let status = v.status().unwrap_or_default();
        assert!(status.contains("Yesterday"), "clash not reported: {status}");
        assert_eq!(v.overrides().conflicts().len(), 1);
    });
}

/// Reset puts an action back and removes it from the file.
#[gpui::test]
fn reset_restores_the_default(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let path = dir.path().to_path_buf();
    let (view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Keybindings, window, cx));

    let today = doc("GoToday").unwrap();
    view.update_in(cx, |v, window, cx| v.start_capture(today, window, cx));
    cx.simulate_keystrokes("cmd-alt-t");
    cx.run_until_parked();
    assert!(keymap_json(dir.path()).unwrap().contains("alt-cmd-t"));

    view.update(cx, |v, cx| v.reset_one(today, cx));
    view.update(cx, |v, _| {
        assert!(v.overrides().is_empty());
        assert_eq!(v.overrides().keys_for(today), platform_keys("cmd-shift-t"));
    });
    assert_eq!(keymap_json(dir.path()).unwrap().trim(), "[]");
}

/// The Settings body is a scroll region, not a growing column: in a short window the key
/// rows scroll inside it and the status line stays on screen.
#[gpui::test]
fn keybindings_scroll_inside_a_short_window(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("keymap.json"), "{ not json").unwrap();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let path = dir.path().to_path_buf();
    let (_view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Keybindings, window, cx));
    cx.simulate_resize(size(px(720.), px(480.)));
    cx.run_until_parked();
    let warning = cx
        .debug_bounds("settings-warning")
        .expect("the unreadable keymap is shown");
    assert!(
        warning.origin.y + warning.size.height <= px(480.) + px(0.5),
        "the notice stays inside the window: {warning:?}"
    );
}

/// ST-1: a pane is one centred 720 px column, one card per category, with the rows of a
/// card touching so the hairline between them is the only separation.
#[gpui::test]
fn keybindings_are_a_readable_column_of_cards(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let path = dir.path().to_path_buf();
    let (_view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Keybindings, window, cx));
    cx.simulate_resize(size(px(1100.), px(760.)));
    cx.run_until_parked();

    let nav = cx
        .debug_bounds("settings-card-Navigation")
        .expect("the Navigation card is drawn");
    let width = f32::from(nav.size.width);
    assert!((width - 720.).abs() < 1.5, "the column is 720 px: {nav:?}");
    // Centred in the pane beside the tab rail, not in the whole window (ST-5).
    let pane = cx.debug_bounds("settings-pane").unwrap();
    let left = f32::from(nav.origin.x) - f32::from(pane.origin.x);
    let right = f32::from(pane.size.width) - left - width;
    assert!(
        (left - right).abs() < 2.,
        "the column is centred in the pane: {left} left, {right} right"
    );
    let app = cx
        .debug_bounds("settings-card-Application")
        .expect("the Application card is drawn");
    assert!(
        (f32::from(app.origin.x) - f32::from(nav.origin.x)).abs() < 1.5
            && (f32::from(app.size.width) - width).abs() < 1.5,
        "every category card shares the column: {app:?}"
    );

    // Rows are stacked flush; the card's hairline separates them (no gap).
    let today = cx.debug_bounds("settings-row-GoToday").unwrap();
    let yesterday = cx.debug_bounds("settings-row-GoYesterday").unwrap();
    assert!(
        (f32::from(yesterday.origin.y) - f32::from(today.origin.y + today.size.height)).abs() < 1.,
        "rows touch: {today:?} then {yesterday:?}"
    );
}

/// ST-5: the tabs are a list down the left, each with an icon, and picking one swaps the
/// pane without moving the rail.
#[gpui::test]
fn side_tabs_switch_panes(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let path = dir.path().to_path_buf();
    let (view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Keybindings, window, cx));
    cx.simulate_resize(size(px(1100.), px(760.)));
    cx.run_until_parked();

    for key in [
        "appearance",
        "keybindings",
        "shortcuts",
        "sync",
        "assistants",
        "help",
        "about",
    ] {
        assert!(
            cx.debug_bounds(match key {
                "appearance" => "settings-nav-appearance",
                "keybindings" => "settings-nav-keybindings",
                "shortcuts" => "settings-nav-shortcuts",
                "sync" => "settings-nav-sync",
                "assistants" => "settings-nav-assistants",
                "about" => "settings-nav-about",
                _ => "settings-nav-help",
            })
            .is_some(),
            "the {key} tab is in the list"
        );
    }
    // The rail fills the left edge and the pane starts where it ends.
    let first = cx.debug_bounds("settings-nav-appearance").unwrap();
    assert!(f32::from(first.origin.x) < 30., "{first:?}");
    let pane = cx.debug_bounds("settings-pane").unwrap();
    assert!(f32::from(pane.origin.x) < 221., "{pane:?}");
    assert!(
        f32::from(pane.size.width) > 800.,
        "the pane takes the rest of the window: {pane:?}"
    );
    // The top tab row is gone (never drawn, so a bounds check is sound).
    assert!(cx.debug_bounds("settings-tab-Keybindings").is_none());

    let appearance = cx.debug_bounds("settings-nav-appearance").unwrap();
    cx.simulate_click(appearance.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.tab()), Tab::Appearance);
    assert!(
        cx.debug_bounds("settings-card-Font").is_some(),
        "the Appearance pane is drawn after the click"
    );

    let sync = cx.debug_bounds("settings-nav-sync").unwrap();
    cx.simulate_click(sync.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.tab()), Tab::Sync);
    assert!(
        cx.debug_bounds("settings-sync").is_some(),
        "the Sync pane is drawn after the click"
    );

    let assistants = cx.debug_bounds("settings-nav-assistants").unwrap();
    cx.simulate_click(assistants.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.tab()), Tab::Assistants);
    assert!(
        cx.debug_bounds("settings-assistants").is_some(),
        "the Assistants pane is drawn after the click"
    );

    let about = cx.debug_bounds("settings-nav-about").unwrap();
    cx.simulate_click(about.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.tab()), Tab::About);
    assert!(cx.debug_bounds("settings-about-version").is_some());
    assert!(cx.debug_bounds("settings-about-commit").is_some());
}

/// ST-5: the Sync tab reports the transport in force and never a secret. The facts are
/// built from the config the app resolved at launch, which holds the token and passphrase.
#[gpui::test]
fn the_sync_tab_shows_the_transport(cx: &mut TestAppContext) {
    use utopia_ui::sync_runner::{SyncConfig, SyncFacts, SyncTarget};
    let cfg = SyncConfig {
        target: SyncTarget::Relay {
            url: "https://relay.example".into(),
            token: Some("s3cret-token".into()),
        },
        graph: "graph-123".into(),
        passphrase: Some("hunter2".into()),
    };
    let facts = SyncFacts::from_config(&cfg);
    // The token and the passphrase are never carried into the view.
    let shown = format!("{facts:?}");
    assert!(facts.encrypted);
    assert!(shown.contains("https://relay.example"), "{shown}");
    assert!(!shown.contains("s3cret-token") && !shown.contains("hunter2"));

    let dir = tempfile::tempdir().unwrap();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
        cx.set_global(facts.clone());
    });
    let path = dir.path().to_path_buf();
    let (_view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Sync, window, cx));
    cx.simulate_resize(size(px(1100.), px(760.)));
    cx.run_until_parked();
    assert!(cx.debug_bounds("settings-sync").is_some());
    assert!(
        cx.debug_bounds("settings-sync-transport").is_some(),
        "the transport has a row of its own"
    );
}

/// §12.3, Settings → Sync "Live updates": the choice is machine-local, it is written to
/// `settings.json` (not to the per-graph sync settings), and the open windows apply it.
#[gpui::test]
fn the_sync_tab_offers_the_live_updates_choice(cx: &mut TestAppContext) {
    use utopia_ui::appearance::{self, RealtimeMode};
    let dir = tempfile::tempdir().unwrap();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let path = dir.path().to_path_buf();
    let (view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Sync, window, cx));
    cx.simulate_resize(size(px(1100.), px(760.)));
    cx.run_until_parked();

    assert!(cx.debug_bounds("settings-sync-realtime").is_some());
    assert_eq!(
        view.read_with(cx, |_, app| appearance::sync_realtime(app)),
        RealtimeMode::Always,
        "always is the default"
    );
    // The card speaks to someone who has never heard of a socket: what the choice does
    // for them, that nothing is lost, and no transport jargon.
    let words = format!(
        "{} {} {} {}",
        utopia_ui::settings::LIVE_UPDATES_TITLE,
        utopia_ui::settings::LIVE_UPDATES_CAPTION,
        RealtimeMode::Always.label(),
        RealtimeMode::WhileActive.label()
    );
    for jargon in ["WebSocket", "socket", "polling", "Polling", "\u{2014}"] {
        assert!(!words.contains(jargon), "{jargon:?} in {words:?}");
    }
    assert!(
        utopia_ui::settings::LIVE_UPDATES_CAPTION.contains(RealtimeMode::WhileActive.label()),
        "the caption names the choice it explains"
    );
    assert!(utopia_ui::settings::LIVE_UPDATES_CAPTION.contains("Nothing is lost"));
    let while_active = cx
        .debug_bounds("settings-sync-realtime-while_active")
        .expect("the choice is a control");
    cx.simulate_click(while_active.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |_, app| appearance::sync_realtime(app)),
        RealtimeMode::WhileActive,
        "the choice applies at once"
    );
    let saved = std::fs::read_to_string(dir.path().join("settings.json")).unwrap();
    assert!(
        saved.contains("\"sync_realtime\": \"while_active\""),
        "the local settings file holds it: {saved}"
    );
    assert!(
        !dir.path().join("sync").exists(),
        "the per-graph sync settings are untouched"
    );

    let always = cx.debug_bounds("settings-sync-realtime-always").unwrap();
    cx.simulate_click(always.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |_, app| appearance::sync_realtime(app)),
        RealtimeMode::Always
    );
    let saved = std::fs::read_to_string(dir.path().join("settings.json")).unwrap();
    assert!(saved.contains("\"sync_realtime\": \"always\""), "{saved}");
}

/// ST-5: Help is one readable column now that the topics sit above it instead of in a
/// second sidebar; the 640 px screenshots fit in the 720 px column.
#[gpui::test]
fn help_screenshots_fit_the_column(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let path = dir.path().to_path_buf();
    let (_view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Help, window, cx));
    cx.simulate_resize(size(px(1100.), px(760.)));
    cx.run_until_parked();
    let pane = cx.debug_bounds("settings-pane").unwrap();
    let shot = cx
        .debug_bounds("help-shot")
        .expect("the topic has a screenshot");
    assert!((f32::from(shot.size.width) - 640.).abs() < 1.5, "{shot:?}");
    assert!(
        f32::from(shot.origin.x) >= f32::from(pane.origin.x)
            && f32::from(shot.origin.x + shot.size.width)
                <= f32::from(pane.origin.x + pane.size.width),
        "the screenshot is inside the pane: {shot:?} in {pane:?}"
    );
}

/// ST-4: the field at the top narrows the rows by name, description or key, and no match
/// says so instead of showing an empty pane.
#[gpui::test]
fn search_filters_by_name_description_and_key(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let path = dir.path().to_path_buf();
    let (view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Keybindings, window, cx));
    cx.simulate_resize(size(px(1100.), px(760.)));
    cx.run_until_parked();
    let all = view.read_with(cx, |v, _| v.visible_actions().len());
    assert_eq!(all, utopia_ui::actions::CATALOG.len());

    let field = cx
        .debug_bounds("settings-search")
        .expect("the filter field");
    cx.simulate_click(field.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    cx.simulate_input("zoom");
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.query().to_string()), "zoom");
    assert_eq!(
        view.read_with(cx, |v, _| v.visible_actions()),
        ["ZoomIn", "ZoomOut"],
        "by name"
    );

    // By keys, in the spelling the catalog stores them in.
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |v, _| v.visible_actions()).len(),
        all,
        "escape clears the filter"
    );
    let field = cx
        .debug_bounds("settings-search")
        .expect("the filter field");
    cx.simulate_click(field.center(), gpui::Modifiers::default());
    cx.simulate_input("cmd-shift-y");
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |v, _| v.visible_actions()),
        ["GoYesterday"],
        "by key"
    );

    // By description ("cheat sheet" is in ShowShortcuts' help text).
    cx.simulate_keystrokes("escape");
    let field = cx
        .debug_bounds("settings-search")
        .expect("the filter field");
    cx.simulate_click(field.center(), gpui::Modifiers::default());
    cx.simulate_input("cheat");
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |v, _| v.visible_actions()),
        ["ShowShortcuts"],
        "by description"
    );

    // Nothing matches: the pane says so.
    cx.simulate_keystrokes("escape");
    let field = cx
        .debug_bounds("settings-search")
        .expect("the filter field");
    cx.simulate_click(field.center(), gpui::Modifiers::default());
    cx.simulate_input("zzzz");
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| v.visible_actions().is_empty()));
    assert!(
        cx.debug_bounds("settings-no-match").is_some(),
        "the empty state is drawn"
    );
}

/// ST-2: the key chip is the control. Clicking it records keys, a changed row shows the
/// small ↺, and the Change button is gone.
#[gpui::test]
fn the_key_chip_records_and_resets(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let path = dir.path().to_path_buf();
    let (view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Keybindings, window, cx));
    cx.simulate_resize(size(px(1100.), px(760.)));
    cx.run_until_parked();

    assert!(
        cx.debug_bounds("settings-change-GoToday").is_none(),
        "no separate Change button (never drawn, so a bounds check is sound)"
    );
    assert!(
        cx.debug_bounds("settings-reset-GoToday").is_none(),
        "the ↺ only appears once the row changed"
    );

    let chip = cx
        .debug_bounds("settings-chip-GoToday")
        .expect("the key chip is the control");
    cx.simulate_click(chip.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    let today = doc("GoToday").unwrap();
    assert_eq!(
        view.read_with(cx, |v, _| v.capturing().map(|d| d.action)),
        Some("GoToday"),
        "clicking the chip starts recording"
    );

    cx.simulate_keystrokes("cmd-alt-t");
    cx.run_until_parked();
    view.read_with(cx, |v, _| {
        assert!(v.capturing().is_none());
        assert_eq!(v.overrides().keys_for(today), "alt-cmd-t");
    });
    assert!(
        cx.debug_bounds("settings-reset-GoToday").is_some(),
        "the changed row carries the ↺"
    );

    // Clicking the ↺ puts the catalog default back.
    let reset = cx.debug_bounds("settings-reset-GoToday").unwrap();
    cx.simulate_click(reset.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    view.read_with(cx, |v, _| {
        assert!(v.overrides().is_empty());
        assert_eq!(v.overrides().keys_for(today), platform_keys("cmd-shift-t"));
    });
}

/// ST-3: a clash is an amber line under each of the two rows, and its link jumps to the
/// other row instead of only naming it.
#[gpui::test]
fn a_clash_is_shown_inline_and_links_to_the_other_row(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let path = dir.path().to_path_buf();
    let (view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Keybindings, window, cx));
    cx.simulate_resize(size(px(1100.), px(760.)));
    cx.run_until_parked();

    let today = doc("GoToday").unwrap();
    view.update_in(cx, |v, window, cx| v.start_capture(today, window, cx));
    cx.simulate_keystrokes(&platform_keys("cmd-shift-y"));
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |v, _| v.overrides().conflicts().len()),
        1
    );

    let chip = cx
        .debug_bounds("settings-chip-GoToday")
        .expect("the rebound row's key chip");
    let line = cx
        .debug_bounds("settings-clash-GoToday")
        .expect("the clash line under the row");
    assert!(
        f32::from(line.origin.y) >= f32::from(chip.origin.y + chip.size.height) - 1.,
        "the line sits under the row's own line: {chip:?} then {line:?}"
    );
    // Both rows say who else uses the keys, so whichever one you are looking at, it shows.
    assert!(
        cx.debug_bounds("settings-clash-GoYesterday").is_some(),
        "the other row carries the line too"
    );

    let link = cx
        .debug_bounds("settings-clash-link-GoToday-GoYesterday")
        .expect("the other action is a link");
    cx.simulate_click(link.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |v, _| v.flashed()),
        Some("GoYesterday"),
        "the link jumps to the other row"
    );
}

/// ST-3: a clash across categories jumps the list to the other card, so "Also used by
/// Quit" actually takes you to Quit rather than naming it out of reach.
#[gpui::test]
fn a_clash_link_scrolls_to_the_other_card(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut o = Overrides::default();
    o.set("GoToday", "cmd-q");
    std::fs::write(dir.path().join("keymap.json"), o.to_json()).unwrap();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let path = dir.path().to_path_buf();
    let (view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Keybindings, window, cx));
    cx.simulate_resize(size(px(1100.), px(760.)));
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.key_list_offset()), 0.);

    let link = cx
        .debug_bounds("settings-clash-link-GoToday-Quit")
        .expect("Quit is linked under Today");
    cx.simulate_click(link.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.flashed()), Some("Quit"));
    assert!(
        view.read_with(cx, |v, _| v.key_list_offset()) < -100.,
        "the list scrolled down to the Application card"
    );
}

/// A clash link must reveal the *row* it names, not just its category: "New Block" shares
/// Cmd+A with "Select All" in the 25-row Editing card, and scrolling only to that card leaves
/// Select All above the viewport. The window is tall enough for the Outline row to be on
/// screen so the link can be clicked.
#[gpui::test]
fn a_clash_link_reveals_a_row_in_a_tall_category(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut o = Overrides::default();
    o.set("Newline", "cmd-a");
    std::fs::write(dir.path().join("keymap.json"), o.to_json()).unwrap();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let path = dir.path().to_path_buf();
    let (view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Keybindings, window, cx));
    // 1230: Navigation grew a row with Tasks (PRD §9.2.2), and the New Block row must
    // still be on screen to be clicked.
    cx.simulate_resize(size(px(1100.), px(1230.)));
    cx.run_until_parked();
    let pane = cx.debug_bounds("settings-keys").unwrap();
    let link = cx
        .debug_bounds("settings-clash-link-Newline-SelectAll")
        .expect("the link under New Block");
    cx.simulate_click(link.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.flashed()), Some("SelectAll"));
    let row = cx
        .debug_bounds("settings-row-SelectAll")
        .expect("the Select All row");
    assert!(
        f32::from(row.origin.y) >= f32::from(pane.origin.y) - 1.
            && f32::from(row.origin.y + row.size.height)
                <= f32::from(pane.origin.y + pane.size.height) + 1.,
        "the target row is in the viewport: {row:?} in {pane:?}"
    );
}

/// The filter may hide the row a clash link points at; following the link must reveal it
/// rather than only highlighting a row that is not on screen.
#[gpui::test]
fn a_clash_link_reveals_a_row_the_filter_hides(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut o = Overrides::default();
    o.set("GoToday", "cmd-q");
    std::fs::write(dir.path().join("keymap.json"), o.to_json()).unwrap();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let path = dir.path().to_path_buf();
    let (view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Keybindings, window, cx));
    cx.simulate_resize(size(px(1100.), px(760.)));
    cx.run_until_parked();
    let field = cx.debug_bounds("settings-search").unwrap();
    cx.simulate_click(field.center(), gpui::Modifiers::default());
    cx.simulate_input("today");
    cx.run_until_parked();
    let filtered = view.read_with(cx, |v, _| v.visible_actions());
    assert!(filtered.contains(&"GoToday"), "{filtered:?}");
    assert!(
        !filtered.contains(&"Quit"),
        "the target is hidden: {filtered:?}"
    );
    let link = cx
        .debug_bounds("settings-clash-link-GoToday-Quit")
        .expect("the link under Today");
    let pane = cx.debug_bounds("settings-keys").unwrap();
    cx.simulate_click(link.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.flashed()), Some("Quit"));
    assert_eq!(
        view.read_with(cx, |v, _| v.query().to_string()),
        "",
        "the filter is cleared so the target is really shown"
    );
    let row = cx.debug_bounds("settings-row-Quit").expect("the Quit row");
    assert!(
        f32::from(row.origin.y) >= f32::from(pane.origin.y) - 1.
            && f32::from(row.origin.y + row.size.height)
                <= f32::from(pane.origin.y + pane.size.height) + 1.,
        "the target row is in the viewport: {row:?} in {pane:?}"
    );
}

/// Two rows can link to the same action. Each link is scoped to its own row, so the second
/// row's link (which shares the target with the first) is still live: GPUI element ids are
/// nested under the row, not shared across rows.
#[gpui::test]
fn the_second_rows_clash_link_is_live(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut o = Overrides::default();
    o.set("GoToday", "cmd-q");
    o.set("GoYesterday", "cmd-q");
    std::fs::write(dir.path().join("keymap.json"), o.to_json()).unwrap();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let path = dir.path().to_path_buf();
    let (view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Keybindings, window, cx));
    cx.simulate_resize(size(px(1100.), px(760.)));
    cx.run_until_parked();
    // Yesterday's link to Quit is the later of the two rows' "Also used by Quit" links.
    let link = cx
        .debug_bounds("settings-clash-link-GoYesterday-Quit")
        .expect("Yesterday's link to Quit");
    cx.simulate_click(link.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |v, _| v.flashed()),
        Some("Quit"),
        "the second row's link to the same action is live"
    );
    // And the first row's link to the same action still exists under its own id.
    let first = cx
        .debug_bounds("settings-clash-link-GoToday-Quit")
        .expect("Today's link to Quit");
    assert!(first.size.width > px(0.));
}

/// A `keymap.json` that cannot be read must not take the window down with it (rule 11).
#[gpui::test]
fn a_broken_keymap_is_reported_not_fatal(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("keymap.json"), "{ not json").unwrap();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let path = dir.path().to_path_buf();
    let (view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Keybindings, window, cx));
    cx.run_until_parked();
    view.update(cx, |v, _| {
        assert!(v.overrides().is_empty());
        assert!(
            v.warning().is_some(),
            "the user is told the file was unreadable"
        );
    });
}

/// `settings-key-capture.md`, issue 4: the startup warning ("keymap.json: …") shared the
/// status line with action messages, and `start_capture` cleared that line, so the first
/// chip click erased the only sign that what is in force is not what is on disk. A warning
/// is a condition, not the result of an action: it keeps its own line.
#[gpui::test]
fn a_startup_warning_outlives_a_rebind(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("keymap.json"), "{ not json").unwrap();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let path = dir.path().to_path_buf();
    let (view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Keybindings, window, cx));
    cx.simulate_resize(size(px(1100.), px(760.)));
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("settings-warning").is_some(),
        "the unreadable keymap is reported when the window opens"
    );

    let today = doc("GoToday").unwrap();
    view.update_in(cx, |v, window, cx| v.start_capture(today, window, cx));
    cx.simulate_keystrokes("cmd-alt-t");
    cx.run_until_parked();

    view.read_with(cx, |v, _| {
        assert!(
            v.status().unwrap_or_default().contains("Today is now"),
            "the rebind is reported"
        );
        assert!(
            v.warning().is_some_and(|w| w.contains("keymap.json")),
            "the warning is still there: {:?}",
            v.warning()
        );
    });
    assert!(
        cx.debug_bounds("settings-warning").is_some(),
        "and its line is still drawn after the message"
    );
}

/// QJ-5: what the palette shows for a command is the keys in force. Settings installs a
/// rebinding at once, so a row must describe the new chord, not the catalog default.
#[gpui::test]
fn a_rebinding_changes_the_keys_a_command_shows(cx: &mut TestAppContext) {
    use utopia_ui::actions::reinstall;
    let mut o = Overrides::default();
    o.set("GoToday", "alt-cmd-t");
    cx.update(|cx| {
        install_keymap(cx, None);
        reinstall(cx, &o);
    });
    let keys = cx.update(|cx| active_keys(cx, doc("GoToday").unwrap()));
    assert_eq!(keys, "alt-cmd-t");
    assert_eq!(
        utopia_ui::actions::pretty_keys(&keys),
        "⌥⌘T",
        "rendered the way the palette draws it"
    );
    // An action nobody rebound still reports its catalog default.
    let other = cx.update(|cx| active_keys(cx, doc("GoYesterday").unwrap()));
    assert_eq!(other, platform_keys("cmd-shift-y"));
}

/// A rebound action answers to its new keys only: the default it replaced is not left
/// installed alongside, invisible in Settings but still firing.
#[gpui::test]
fn rebinding_replaces_the_default_keys(cx: &mut TestAppContext) {
    use utopia_ui::actions::{install, GoToday};
    let mut o = Overrides::default();
    o.set("GoToday", "alt-cmd-t");
    cx.update(|cx| install(cx, &o));
    let keys: Vec<String> = cx.update(|cx| {
        cx.key_bindings()
            .borrow()
            .bindings_for_action(&GoToday)
            .map(|b| {
                b.keystrokes()
                    .iter()
                    .map(|k| k.unparse())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect()
    });
    assert_eq!(keys, ["alt-cmd-t"]);
}

/// Review fix: an override whose keys cannot be used (empty, or not a keystroke) is
/// ignored with a warning, and the action keeps its default rather than ending up with
/// no binding at all (rule 11: degrade, don't break). Since the keymap overrides fix, the
/// warning names the action: an entry that cannot be bound is a state the editor shows.
#[gpui::test]
fn an_unusable_override_keeps_the_default(cx: &mut TestAppContext) {
    use utopia_ui::actions::{install, GoToday};
    for bad in ["", "   ", "nonsense-key"] {
        let (o, warnings) =
            Overrides::from_json(&format!(r#"[{{"key":"{bad}","action":"GoToday"}}]"#));
        assert_eq!(warnings.len(), 1, "the unusable entry is reported: {bad:?}");
        assert!(warnings[0].contains("GoToday"), "{}", warnings[0]);
        cx.update(|cx| {
            cx.clear_key_bindings();
            install(cx, &o);
        });
        let keys: Vec<String> = cx.update(|cx| {
            cx.key_bindings()
                .borrow()
                .bindings_for_action(&GoToday)
                .map(|b| {
                    b.keystrokes()
                        .iter()
                        .map(|k| k.unparse())
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .collect()
        });
        assert_eq!(keys, [platform_keys("cmd-shift-t")], "override {bad:?}");
    }
}

/// Keymap machine doc, issue 1: a `keymap.json` entry whose keys gpui cannot parse used to
/// be shown as the row's binding while the app kept the default. The row must show what the
/// user wrote *and* say that the default is what works (§9.1, ST-3, rule 11).
#[gpui::test]
fn an_unusable_entry_is_marked_and_the_default_is_in_force(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("keymap.json"),
        r#"[{"key":"nonsense-key","action":"GoToday"}]"#,
    )
    .unwrap();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let path = dir.path().to_path_buf();
    let (view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Keybindings, window, cx));
    cx.simulate_resize(size(px(1100.), px(760.)));
    cx.run_until_parked();

    let today = doc("GoToday").unwrap();
    view.read_with(cx, |v, _| {
        assert_eq!(
            v.overrides().keys_for(today),
            platform_keys("cmd-shift-t"),
            "the default is what gpui uses, so it is what the row shows as in force"
        );
    });
    assert!(
        cx.debug_bounds("settings-invalid-GoToday").is_some(),
        "the row says the written keys cannot be used"
    );
}

/// Keymap machine doc, issue 2: a write that fails was overwritten by the rebind's own status
/// line, so the next launch silently went back to the old file. The failure is now a state of
/// its own and stays on screen next to the message (§9.1).
#[gpui::test]
fn a_failed_save_is_reported_after_the_rebind(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    // A directory where the file should go: `Overrides::save` fails every time.
    std::fs::create_dir(dir.path().join("keymap.json")).unwrap();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let path = dir.path().to_path_buf();
    let (view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Keybindings, window, cx));
    cx.simulate_resize(size(px(1100.), px(760.)));
    cx.run_until_parked();

    let today = doc("GoToday").unwrap();
    view.update_in(cx, |v, window, cx| v.start_capture(today, window, cx));
    cx.simulate_keystrokes("cmd-alt-t");
    cx.run_until_parked();

    view.read_with(cx, |v, _| {
        assert_eq!(
            v.overrides().keys_for(today),
            "alt-cmd-t",
            "the keys are live for this session"
        );
        assert!(
            v.status().unwrap_or_default().contains("Today is now"),
            "the rebind is still reported"
        );
        assert!(
            v.unsaved().is_some_and(|e| e.contains("Could not save")),
            "the failed write is a state of its own"
        );
    });
    assert!(
        cx.debug_bounds("settings-unsaved").is_some(),
        "and so is the fact that it is not on disk"
    );
}

/// Keymap machine doc, issue 3: rebinding Bold (editor only) onto Cmd+C, which Copy answers
/// to in the editor as well, is a clash with the action it fights (ST-3, §9.1).
#[gpui::test]
fn a_clash_across_contexts_is_reported(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let path = dir.path().to_path_buf();
    let (view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Keybindings, window, cx));
    cx.simulate_resize(size(px(1100.), px(760.)));
    cx.run_until_parked();

    let bold = doc("Bold").unwrap();
    view.update_in(cx, |v, window, cx| v.start_capture(bold, window, cx));
    cx.simulate_keystrokes("cmd-c");
    cx.run_until_parked();

    view.read_with(cx, |v, _| {
        let status = v.status().unwrap_or_default();
        assert!(
            status.contains("Copy"),
            "Copy is dead in the editor now: {status}"
        );
    });
    assert!(
        cx.debug_bounds("settings-clash-Bold").is_some(),
        "the row carries the clash line"
    );
}

mod appearance {
    use chrono::NaiveDate;
    use gpui::{AppContext as _, Modifiers, TestAppContext, VisualTestContext};
    use utopia_core::PageId;
    use utopia_store::Store;
    use utopia_ui::actions::install_keymap;
    use utopia_ui::app_state::AppState;
    use utopia_ui::appearance::{self, Density, Indent, UiFont};
    use utopia_ui::settings::{SettingsView, Tab};
    use utopia_ui::theme::Theme;
    use utopia_ui::workspace::Workspace;

    fn settings_json(dir: &std::path::Path) -> Option<serde_json::Value> {
        let s = std::fs::read_to_string(dir.join("settings.json")).ok()?;
        Some(serde_json::from_str(&s).expect("settings.json is JSON"))
    }

    /// Open the main window's launch page and its right sidebar, as a user would.
    fn open_sidebar(w: &mut VisualTestContext) {
        let ws = w
            .update(|window, _| window.root::<Workspace>())
            .flatten()
            .expect("the workspace root");
        ws.update_in(w, |this, window, cx| this.open_launch_page(window, cx));
        w.run_until_parked();
        w.simulate_keystrokes("escape cmd-shift-\\");
        w.run_until_parked();
    }

    fn show_every_appearance_card(settings: gpui::AnyWindowHandle, cx: &mut TestAppContext) {
        let s = VisualTestContext::from_window(settings, cx);
        s.simulate_resize(gpui::size(gpui::px(1100.), gpui::px(2300.)));
        s.run_until_parked();
    }

    /// A main window and the Settings window, both open, as in the app.
    fn open_both(
        cx: &mut TestAppContext,
        dir: &std::path::Path,
    ) -> (gpui::AnyWindowHandle, gpui::AnyWindowHandle) {
        let path = dir.to_path_buf();
        cx.update(|cx| {
            cx.set_global(Theme::light());
            install_keymap(cx, None);
            appearance::install(cx, &path);
        });
        let mut store = Store::open_in_memory().unwrap();
        store.set_today(Some(NaiveDate::from_ymd_opt(2026, 11, 2).unwrap()));
        let app = cx.new(|_| AppState::new(store));
        let main = cx.add_window(|window, cx| Workspace::new(app, window, cx));
        let settings =
            cx.add_window(move |window, cx| SettingsView::new(path, Tab::Appearance, window, cx));
        cx.run_until_parked();
        show_every_appearance_card(settings.into(), cx);
        (main.into(), settings.into())
    }

    /// A main window showing "Target" (referenced by a block with four children) and the
    /// Settings window, both open, as in the app (LR-4).
    fn open_both_with_reference(
        cx: &mut TestAppContext,
        dir: &std::path::Path,
    ) -> (
        gpui::AnyWindowHandle,
        gpui::AnyWindowHandle,
        utopia_core::PageId,
        VisualTestContext,
    ) {
        use utopia_core::{BlockId, BlockKind, Command};
        let path = dir.to_path_buf();
        cx.update(|cx| {
            cx.set_global(Theme::light());
            install_keymap(cx, None);
            appearance::install(cx, &path);
        });
        let mut store = Store::open_in_memory().unwrap();
        store.set_today(Some(NaiveDate::from_ymd_opt(2026, 11, 2).unwrap()));
        let target = store.create_page("Target").unwrap();
        let src = store.create_page("Source").unwrap();
        let link = BlockId::new();
        let mut cmds = vec![Command::InsertBlock {
            id: link.clone(),
            parent: None,
            after: None,
            text: "The release depends on [[Target]]".into(),
            kind: BlockKind::Bullet,
        }];
        let mut after = None;
        for n in 1..=4 {
            let id = BlockId::new();
            cmds.push(Command::InsertBlock {
                id: id.clone(),
                parent: Some(link.clone()),
                after: after.clone(),
                text: format!("Reason {n}"),
                kind: BlockKind::Bullet,
            });
            after = Some(id);
        }
        store.execute(&src, cmds, Default::default()).unwrap();
        store.sync_index().unwrap();
        let app = cx.new(|_| AppState::new(store));
        let main: gpui::AnyWindowHandle = cx
            .add_window(|window, cx| Workspace::new(app, window, cx))
            .into();
        let settings =
            cx.add_window(move |window, cx| SettingsView::new(path, Tab::Appearance, window, cx));
        cx.run_until_parked();
        show_every_appearance_card(settings.into(), cx);
        let mut w = VisualTestContext::from_window(main, cx);
        let ws = w
            .update(|window, _| window.root::<Workspace>())
            .flatten()
            .expect("workspace root");
        ws.update_in(&mut w, |w, window, cx| {
            w.open(target.clone(), None, None, false, window, cx)
        });
        w.run_until_parked();
        (main, settings.into(), target, w)
    }

    /// DESIGN.md §2.2: Geist is a pair. Picking it sets Geist at every window's root,
    /// Geist Mono for labels and code, and saves `"font": "geist"`.
    #[gpui::test]
    fn choosing_geist_sets_the_pair_and_is_saved(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (main, settings) = open_both(cx, dir.path());
        let mut s = VisualTestContext::from_window(settings, cx);
        s.run_until_parked();
        let option = s
            .debug_bounds("settings-font-geist")
            .expect("the Geist choice is shown");
        s.simulate_click(option.center(), Modifiers::default());
        s.run_until_parked();

        assert_eq!(s.update(|_, cx| appearance::ui_font(cx)), UiFont::Geist);
        assert!(s.debug_bounds("settings-ui-font-geist").is_some());
        let mut w = VisualTestContext::from_window(main, cx);
        w.run_until_parked();
        assert!(w.debug_bounds("ui-font-geist").is_some());
        // The pairing itself; the process-wide value it feeds is shared with the other
        // tests in this binary, which run in parallel.
        assert_eq!(
            (UiFont::Geist.label_mono(), UiFont::Geist.code_mono()),
            ("Geist Mono", "Geist Mono")
        );
        assert_eq!(settings_json(dir.path()).unwrap()["font"], "geist");

        let option = s.debug_bounds("settings-font-system").unwrap();
        s.simulate_click(option.center(), Modifiers::default());
        s.run_until_parked();
        assert_eq!(s.update(|_, cx| appearance::ui_font(cx)), UiFont::System);
    }

    /// Settings → Appearance: DESIGN.md §2.2 makes the system font the default; picking
    /// IBM Plex Sans applies it to every open window at once and writes it to
    /// `settings.json` (not `keymap.json`), versioned, and System can be picked back.
    #[gpui::test]
    fn choosing_a_font_applies_everywhere_and_is_saved(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (main, settings) = open_both(cx, dir.path());
        assert_eq!(cx.update(|cx| appearance::ui_font(cx)), UiFont::System);
        assert!(settings_json(dir.path()).is_none(), "nothing saved yet");
        {
            let mut w = VisualTestContext::from_window(main, cx);
            assert!(w.debug_bounds("ui-font-system").is_some());
        }

        let mut s = VisualTestContext::from_window(settings, cx);
        s.run_until_parked();
        assert!(s.debug_bounds("settings-ui-font-system").is_some());
        let option = s
            .debug_bounds("settings-font-ibm-plex-sans")
            .expect("the IBM Plex Sans choice is shown");
        s.simulate_click(option.center(), Modifiers::default());
        s.run_until_parked();

        assert_eq!(
            s.update(|_, cx| appearance::ui_font(cx)),
            UiFont::IbmPlexSans
        );
        assert_eq!(
            s.update(|_, cx| appearance::font_family(cx)),
            "IBM Plex Sans",
            "the family the bundled faces register under"
        );
        // Both windows were drawn again with the new family at their root, unprompted.
        assert!(s.debug_bounds("settings-ui-font-ibm-plex-sans").is_some());
        let mut w = VisualTestContext::from_window(main, cx);
        w.run_until_parked();
        assert!(w.debug_bounds("ui-font-ibm-plex-sans").is_some());

        assert_eq!(
            settings_json(dir.path()),
            Some(serde_json::json!({
                "version": 1,
                "font": "ibm-plex-sans",
                "density": "normal",
                "indent": "wide",
                "smooth_caret": false,
                "vim": false,
                "ref_children": 2,
                "pinned": [],
                "right_sidebar_width": 380.0,
                "view_mode": "single",
                "page_cards": "separate",
                "sidebar_icons": "gray",
                "window_material": "under_window",
                "sync_realtime": "always",
                "sf_variants": ["cv07", "cv06"],
            }))
        );
        assert!(
            !dir.path().join("keymap.json").exists(),
            "the font is not a keybinding"
        );

        // And back: System is written down too, so the choice is explicit.
        let mut s = VisualTestContext::from_window(settings, cx);
        let option = s.debug_bounds("settings-font-system").unwrap();
        s.simulate_click(option.center(), Modifiers::default());
        s.run_until_parked();
        assert_eq!(s.update(|_, cx| appearance::ui_font(cx)), UiFont::System);
        assert_eq!(
            settings_json(dir.path()).unwrap()["font"],
            "system",
            "switching back is saved"
        );
    }

    #[gpui::test]
    fn ap_1_an_sf_pro_variant_toggles_applies_and_is_saved(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (_main, settings) = open_both(cx, dir.path());
        let mut s = VisualTestContext::from_window(settings, cx);
        s.run_until_parked();
        assert!(s.update(|_, cx| appearance::sf_variant_on(cx, "cv07")));
        assert!(!s.update(|_, cx| appearance::sf_variant_on(cx, "cv08")));

        let row = s
            .debug_bounds("settings-sf-variant-cv08")
            .expect("the slashed zero row is shown with the System font");
        s.simulate_click(row.center(), Modifiers::default());
        s.run_until_parked();
        assert!(s.update(|_, cx| appearance::sf_variant_on(cx, "cv08")));
        assert_eq!(
            settings_json(dir.path()).unwrap()["sf_variants"],
            serde_json::json!(["cv07", "cv06", "cv08"])
        );
        assert_eq!(
            s.update(|_, cx| UiFont::System
                .features(&appearance::sf_variants(cx))
                .tag_value_list()
                .to_vec()),
            [
                ("cv07".to_string(), 1),
                ("cv06".to_string(), 1),
                ("cv08".to_string(), 1)
            ]
        );

        let row = s.debug_bounds("settings-sf-variant-cv07").unwrap();
        s.simulate_click(row.center(), Modifiers::default());
        s.run_until_parked();
        assert!(!s.update(|_, cx| appearance::sf_variant_on(cx, "cv07")));
        assert_eq!(
            settings_json(dir.path()).unwrap()["sf_variants"],
            serde_json::json!(["cv06", "cv08"])
        );

        let reset = s
            .debug_bounds("settings-sf-variants-reset")
            .expect("Reset shows once the set differs from the default");
        s.simulate_click(reset.center(), Modifiers::default());
        s.run_until_parked();
        assert_eq!(
            s.update(|_, cx| appearance::sf_variants(cx)),
            ["cv07", "cv06"]
        );
        assert_eq!(
            settings_json(dir.path()).unwrap()["sf_variants"],
            serde_json::json!(["cv07", "cv06"])
        );
    }

    #[gpui::test]
    fn ap_1_sf_pro_variants_are_offered_only_with_the_system_font(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("settings.json"),
            r#"{"version": 1, "font": "geist", "sf_variants": ["cv08"]}"#,
        )
        .unwrap();
        let (_main, settings) = open_both(cx, dir.path());
        let mut s = VisualTestContext::from_window(settings, cx);
        s.run_until_parked();
        assert!(s.debug_bounds("settings-font-geist").is_some());
        assert!(s.debug_bounds("settings-sf-variant-cv08").is_none());
        assert!(s
            .update(|_, cx| UiFont::Geist.features(&appearance::sf_variants(cx)))
            .tag_value_list()
            .is_empty());

        let option = s.debug_bounds("settings-font-system").unwrap();
        s.simulate_click(option.center(), Modifiers::default());
        s.run_until_parked();
        assert!(s.debug_bounds("settings-sf-variant-cv08").is_some());
        assert!(s.update(|_, cx| appearance::sf_variant_on(cx, "cv08")));
        assert!(s.debug_bounds("settings-sf-variants-reset").is_some());
    }

    /// ALL-5: density is a local preference like the font. Normal is the default; picking
    /// Tight or Relaxed applies to every open window and is written to settings.json;
    /// Normal can be picked back.
    #[gpui::test]
    fn choosing_density_applies_everywhere_and_is_saved(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (main, settings) = open_both(cx, dir.path());
        assert_eq!(cx.update(|cx| appearance::density(cx)), Density::Normal);
        assert!(settings_json(dir.path()).is_none(), "nothing saved yet");
        {
            let mut w = VisualTestContext::from_window(main, cx);
            assert!(w.debug_bounds("ui-density-normal").is_some());
        }

        let mut s = VisualTestContext::from_window(settings, cx);
        s.run_until_parked();
        assert!(s.debug_bounds("settings-ui-density-normal").is_some());
        for (key, option, root, main_root, want) in [
            (
                "relaxed",
                "settings-density-relaxed",
                "settings-ui-density-relaxed",
                "ui-density-relaxed",
                Density::Relaxed,
            ),
            (
                "tight",
                "settings-density-tight",
                "settings-ui-density-tight",
                "ui-density-tight",
                Density::Tight,
            ),
        ] {
            let option = s
                .debug_bounds(option)
                .unwrap_or_else(|| panic!("the {key} choice is shown"));
            s.simulate_click(option.center(), Modifiers::default());
            s.run_until_parked();

            assert_eq!(s.update(|_, cx| appearance::density(cx)), want);
            assert!(s.debug_bounds(root).is_some(), "{key}");
            let mut w = VisualTestContext::from_window(main, cx);
            w.run_until_parked();
            assert!(
                w.debug_bounds(main_root).is_some(),
                "the main window was redrawn {key} without being asked"
            );
            let saved = settings_json(dir.path()).expect("settings.json written");
            assert_eq!(saved["density"], key);
            assert_eq!(saved["font"], "system", "the font is kept");
        }

        // And back: Normal is explicit in the file, like System.
        let option = s.debug_bounds("settings-density-normal").unwrap();
        s.simulate_click(option.center(), Modifiers::default());
        s.run_until_parked();
        assert_eq!(s.update(|_, cx| appearance::density(cx)), Density::Normal);
        assert_eq!(settings_json(dir.path()).unwrap()["density"], "normal");
    }

    /// DESIGN.md §3.1: the indent step is a local preference like the density. Picking
    /// Narrow applies at once and is written to settings.json; Wide can be picked back.
    #[gpui::test]
    fn choosing_the_indent_step_applies_and_is_saved(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (_main, settings) = open_both(cx, dir.path());
        assert_eq!(cx.update(|cx| appearance::indent(cx)), Indent::Wide);
        assert!(settings_json(dir.path()).is_none(), "nothing saved yet");

        let mut s = VisualTestContext::from_window(settings, cx);
        s.run_until_parked();
        let option = s
            .debug_bounds("settings-indent-narrow")
            .expect("the Narrow choice is shown");
        s.simulate_click(option.center(), Modifiers::default());
        s.run_until_parked();

        assert_eq!(s.update(|_, cx| appearance::indent(cx)), Indent::Narrow);
        let saved = settings_json(dir.path()).expect("settings.json written");
        assert_eq!(saved["indent"], "narrow");
        assert_eq!(saved["font"], "system", "the font is kept");

        let option = s.debug_bounds("settings-indent-wide").unwrap();
        s.simulate_click(option.center(), Modifiers::default());
        s.run_until_parked();
        assert_eq!(s.update(|_, cx| appearance::indent(cx)), Indent::Wide);
        assert_eq!(settings_json(dir.path()).unwrap()["indent"], "wide");
    }

    /// §13.5: the Appearance switch updates the live preference and survives a restart.
    #[gpui::test]
    fn smooth_caret_is_opt_in_and_the_switch_is_saved(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (_main, settings) = open_both(cx, dir.path());
        let mut s = VisualTestContext::from_window(settings, cx);
        s.run_until_parked();

        assert!(!s.update(|_, cx| appearance::smooth_caret(cx)));
        for enabled in [true, false] {
            let toggle = s.debug_bounds("settings-smooth-caret").expect("the switch");
            s.simulate_click(toggle.center(), Modifiers::default());
            s.run_until_parked();

            assert_eq!(s.update(|_, cx| appearance::smooth_caret(cx)), enabled);
            let (saved, warnings) = appearance::Prefs::load(dir.path());
            assert!(warnings.is_empty(), "{warnings:?}");
            assert_eq!(saved.smooth_caret, enabled);
        }
    }

    #[gpui::test]
    fn vm_1_vim_mode_is_opt_in_and_the_switch_is_saved(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        cx.update(|cx| {
            cx.set_global(Theme::light());
            install_keymap(cx, None);
            utopia_ui::appearance::install(cx, dir.path());
        });
        let path = dir.path().to_path_buf();
        let (_view, cx) =
            cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Keybindings, window, cx));
        cx.simulate_resize(gpui::size(gpui::px(1100.), gpui::px(900.)));
        cx.run_until_parked();

        assert!(!cx.update(|_, cx| appearance::vim(cx)));
        for enabled in [true, false] {
            let toggle = cx.debug_bounds("settings-vim").expect("the switch");
            cx.simulate_click(toggle.center(), gpui::Modifiers::default());
            cx.run_until_parked();

            assert_eq!(cx.update(|_, cx| appearance::vim(cx)), enabled);
            let (saved, warnings) = appearance::Prefs::load(dir.path());
            assert!(warnings.is_empty(), "{warnings:?}");
            assert_eq!(saved.vim, enabled);
        }
    }

    /// SB-3: pins live in settings.json (not keymap.json, never the graph). Settings →
    /// Appearance says how many there are and can clear them.
    #[gpui::test]
    fn pinned_pages_are_local_and_cleared_from_settings(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (_main, settings) = open_both(cx, dir.path());
        let page = PageId("page-a".into());
        cx.update(|cx| {
            let on = appearance::toggle_pinned(cx, &page).expect("settings.json is writable");
            assert!(on);
        });
        assert_eq!(
            settings_json(dir.path()).unwrap()["pinned"],
            serde_json::json!(["page-a"]),
            "the pin is local state in settings.json"
        );
        assert!(
            !dir.path().join("keymap.json").exists(),
            "a pin is not a keybinding"
        );

        let mut s = VisualTestContext::from_window(settings, cx);
        s.run_until_parked();
        assert!(
            s.debug_bounds("settings-pinned").is_some(),
            "Settings → Appearance shows the pinned pages"
        );
        let clear = s
            .debug_bounds("settings-clear-pinned")
            .expect("a Clear control when something is pinned");
        s.simulate_click(clear.center(), Modifiers::default());
        s.run_until_parked();
        assert_eq!(
            settings_json(dir.path()).unwrap()["pinned"],
            serde_json::json!([]),
            "Clear unpins every page"
        );
        assert!(s.update(|_, cx| appearance::pinned(cx).is_empty()));
        // Nothing to clear any more. (The old control's debug bounds linger, so assert on
        // view state.) A clear that saved says nothing: the count row shows the result,
        // and only a failed save earns a status line (docs/copy-cleanup.md).
        let view = s
            .update(|window, _| window.root::<SettingsView>())
            .flatten()
            .expect("settings root");
        assert_eq!(view.update(cx, |v, _| v.status().map(str::to_string)), None);
    }

    /// RS-3: the Pinned tab writes through the same local list as the left sidebar's Pinned
    /// group (SB-3), so a pin made there is in `settings.json` and the next launch sees it.
    #[gpui::test]
    fn pinning_a_page_is_written_to_settings_json(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().to_path_buf();
        cx.update(|cx| {
            cx.set_global(Theme::light());
            install_keymap(cx, None);
            appearance::install(cx, &path);
        });
        let mut store = Store::open_in_memory().unwrap();
        store.set_today(Some(NaiveDate::from_ymd_opt(2026, 11, 2).unwrap()));
        let page = store.create_page("Keep me").unwrap();
        let app = cx.new(|_| AppState::new(store));
        let (ws, cx) = cx.add_window_view(|window, cx| Workspace::new(app, window, cx));
        ws.update_in(cx, |w, window, cx| {
            w.open(page.clone(), None, None, false, window, cx)
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("escape cmd-shift-\\");
        cx.run_until_parked();
        let pinned_tab = cx.debug_bounds("panel-pinned").expect("the Pinned tab");
        cx.simulate_click(pinned_tab.center(), Modifiers::default());
        cx.run_until_parked();
        let pin = cx.debug_bounds("pin-current").expect("the pin control");
        cx.simulate_click(pin.center(), Modifiers::default());
        cx.run_until_parked();

        assert_eq!(
            settings_json(dir.path()).expect("settings.json written")["pinned"],
            serde_json::json!([page.as_str()])
        );
        let (prefs, warnings) = appearance::Prefs::load(dir.path());
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(prefs.pinned, vec![page.clone()]);
        assert_eq!(
            prefs.density,
            Density::Normal,
            "pinning does not disturb the other preferences"
        );

        let unpin = cx.debug_bounds("unpin-0").expect("the unpin control");
        cx.simulate_click(unpin.center(), Modifiers::default());
        cx.run_until_parked();
        assert_eq!(
            settings_json(dir.path()).unwrap()["pinned"],
            serde_json::json!([])
        );
    }

    /// RS-4: dragging the sidebar's edge changes its width at once and writes the width to
    /// `settings.json` on release; Settings → Appearance reports it and can reset it.
    #[gpui::test]
    fn the_sidebar_width_is_dragged_and_saved(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (main, settings) = open_both(cx, dir.path());
        let mut w = VisualTestContext::from_window(main, cx);
        open_sidebar(&mut w);
        let handle = w.debug_bounds("right-resize").expect("the 4 px handle");
        let start = handle.center();
        w.simulate_mouse_down(start, gpui::MouseButton::Left, Modifiers::default());
        let to = gpui::point(start.x - gpui::px(80.), start.y);
        w.simulate_mouse_move(to, gpui::MouseButton::Left, Modifiers::default());
        w.simulate_mouse_up(to, gpui::MouseButton::Left, Modifiers::default());
        w.run_until_parked();

        let side = w.debug_bounds("right-sidebar").expect("the sidebar");
        assert!(
            (f32::from(side.size.width) - 460.).abs() < 1.5,
            "dragged 80 px wider: {side:?}"
        );
        assert_eq!(
            settings_json(dir.path()).expect("settings.json written")["right_sidebar_width"],
            serde_json::json!(460.0),
            "one write on release, with the width in it"
        );

        let mut s = VisualTestContext::from_window(settings, cx);
        // The Appearance tab is a scrolling column and this card is its last one, so give
        // the window room to show it rather than clicking bounds that are scrolled away.
        s.simulate_resize(gpui::size(gpui::px(1100.), gpui::px(2300.)));
        s.run_until_parked();
        assert!(
            s.debug_bounds("settings-sidebar-width-460").is_some(),
            "Settings reports the width in force"
        );
        let reset = s
            .debug_bounds("settings-sidebar-reset")
            .expect("the reset control");
        s.simulate_click(reset.center(), Modifiers::default());
        s.run_until_parked();
        assert_eq!(
            settings_json(dir.path()).unwrap()["right_sidebar_width"],
            serde_json::json!(380.0),
            "the default is written down too"
        );
        w.run_until_parked();
        let side = w.debug_bounds("right-sidebar").expect("the sidebar");
        assert!(
            (f32::from(side.size.width) - 380.).abs() < 1.5,
            "the sidebar went back to the default width: {side:?}"
        );
    }

    /// RS-4: the width a previous session left is the width the next one opens with.
    #[gpui::test]
    fn a_saved_sidebar_width_is_used_at_startup(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("settings.json"),
            r#"{"version": 1, "right_sidebar_width": 480}"#,
        )
        .unwrap();
        let (main, _) = open_both(cx, dir.path());
        let mut w = VisualTestContext::from_window(main, cx);
        open_sidebar(&mut w);
        let side = w.debug_bounds("right-sidebar").expect("the sidebar");
        assert!(
            (f32::from(side.size.width) - 480.).abs() < 1.5,
            "the saved width is in force: {side:?}"
        );
    }

    /// The saved choice is what a new launch comes up with.
    #[gpui::test]
    fn a_saved_font_is_used_at_startup(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("settings.json"),
            r#"{"version": 1, "font": "ibm-plex-sans"}"#,
        )
        .unwrap();
        let (main, _) = open_both(cx, dir.path());
        assert_eq!(cx.update(|cx| appearance::ui_font(cx)), UiFont::IbmPlexSans);
        let mut w = VisualTestContext::from_window(main, cx);
        assert!(w.debug_bounds("ui-font-ibm-plex-sans").is_some());
    }

    /// Rule 11: an unknown font in the file comes up as the default (the system font,
    /// §2.2), says so, and the window opens.
    #[gpui::test]
    fn an_unknown_font_falls_back_to_the_default(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("settings.json"),
            r#"{"version": 1, "font": "comic-sans"}"#,
        )
        .unwrap();
        let warnings = cx.update(|cx| appearance::install(cx, dir.path()));
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert_eq!(cx.update(|cx| appearance::ui_font(cx)), UiFont::default());

        let (main, settings) = open_both(cx, dir.path());
        let mut w = VisualTestContext::from_window(main, cx);
        assert!(w.debug_bounds("ui-font-system").is_some());
        let view = settings.downcast::<SettingsView>().unwrap();
        let warning = cx
            .read(|cx| view.read(cx).map(|v| v.warning().map(str::to_string)))
            .unwrap()
            .unwrap_or_default();
        assert!(
            warning.contains("comic-sans"),
            "the user is told: {warning:?}"
        );
        // The file is left as it was until the user picks something.
        assert!(std::fs::read_to_string(dir.path().join("settings.json"))
            .unwrap()
            .contains("comic-sans"));
    }

    /// LR-4: "Children shown in references" is a local preference (rule 9). Picking 0 folds
    /// every child behind the chip in a page that is already open; 3 shows three of four.
    #[gpui::test]
    fn choosing_reference_children_is_saved_and_applies(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (_main, settings, _target, mut w) = open_both_with_reference(cx, dir.path());
        let ix = (0..40)
            .find(|ix| {
                let sel: &'static str = Box::leak(format!("hit-child-{ix}-0").into_boxed_str());
                w.debug_bounds(sel).is_some()
            })
            .expect("the default of two children is shown");
        let (more_four, more_one): (&'static str, &'static str) = (
            Box::leak(format!("hit-more-{ix}-4").into_boxed_str()),
            Box::leak(format!("hit-more-{ix}-1").into_boxed_str()),
        );

        let mut s = VisualTestContext::from_window(settings, cx);
        s.run_until_parked();
        assert!(s.debug_bounds("settings-ref-children-2").is_some());
        let zero = s
            .debug_bounds("settings-ref-children-0")
            .expect("the 0 choice is offered");
        s.simulate_click(zero.center(), Modifiers::default());
        s.run_until_parked();
        assert_eq!(
            settings_json(dir.path()).expect("settings.json written")["ref_children"],
            0
        );
        assert!(s.debug_bounds("settings-ref-children-0").is_some());

        // The page that was already open folds all four behind the chip.
        let mut w = VisualTestContext::from_window(_main, cx);
        w.run_until_parked();
        assert!(
            w.debug_bounds(more_four).is_some(),
            "0 hides all four children"
        );

        let three = s
            .debug_bounds("settings-ref-children-3")
            .expect("the 3 choice is offered");
        s.simulate_click(three.center(), Modifiers::default());
        s.run_until_parked();
        assert_eq!(settings_json(dir.path()).unwrap()["ref_children"], 3);
        let mut w = VisualTestContext::from_window(_main, cx);
        w.run_until_parked();
        assert!(
            w.debug_bounds(more_one).is_some(),
            "three shown, one folded"
        );
    }
}

/// §12.7 and §15.6: transport controls, masked credentials and pairing live in Settings.
#[gpui::test]
fn ac_12_7_sync_setup_selects_transports_and_opens_pairing(cx: &mut TestAppContext) {
    use utopia_sync::setup::{Mode, Preferences};
    use utopia_ui::sync_setup::SyncSetup;
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let (view, cx) = cx.add_window_view(|_, cx| {
        let mut v = SyncSetup::new("Demo".into(), false, cx);
        v.loaded(Preferences::default(), vec![], None, cx);
        v.finish("Ready".into(), cx);
        v
    });
    cx.run_until_parked();
    for (selector, mode, field) in [
        ("sync-relay", Mode::Relay, "sync-url"),
        ("sync-nearby", Mode::Nearby, "sync-host"),
        ("sync-folder", Mode::Folder, "sync-pick-folder"),
    ] {
        let bounds = cx.debug_bounds(selector).unwrap();
        cx.simulate_click(bounds.center(), gpui::Modifiers::default());
        cx.run_until_parked();
        view.update(cx, |v, _| assert_eq!(v.preferences.mode, mode));
        assert!(cx.debug_bounds(field).is_some());
    }
    view.update(cx, |v, cx| v.choose(Mode::Off, cx));
    cx.run_until_parked();
    let bounds = cx.debug_bounds("sync-pair").unwrap();
    cx.simulate_click(bounds.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    view.update(cx, |v, _| assert!(v.pairing));
    assert!(cx.debug_bounds("sync-pairing").is_some());
}

/// §12.7: the graph id is a field while the graph has never synced — so a copy of a graph
/// file can pick its own — and the id in force once it names synced data.
#[gpui::test]
fn ac_12_7_sync_setup_shows_the_graph_id_until_the_graph_syncs(cx: &mut TestAppContext) {
    use utopia_sync::setup::Preferences;
    use utopia_ui::sync_setup::SyncSetup;
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let (view, cx) = cx.add_window_view(|_, cx| {
        let mut v = SyncSetup::new("Demo".into(), true, cx);
        v.loaded(Preferences::default(), vec![], None, cx);
        v.finish("Ready".into(), cx);
        v
    });
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("sync-graph").is_some(),
        "an unsynced graph has a graph-id field"
    );
    // Apply would carry this id; freezing it replaces the field with the id in force.
    view.update(cx, |v, cx| {
        v.graph_input
            .update(cx, |input, cx| input.fill("notes-second", cx));
        v.request(false, cx);
    });
    cx.run_until_parked();
    view.update(cx, |v, _| {
        assert!(v.busy, "the request went out");
        assert_eq!(v.graph, "Demo", "only a successful Apply freezes the id");
        assert!(v.graph_editable);
    });
    view.update(cx, |v, cx| v.freeze_graph("notes-second".into(), cx));
    view.update(cx, |v, _| {
        assert_eq!(v.graph, "notes-second");
        assert!(!v.graph_editable, "a synced graph's id is frozen");
    });
}

/// §12.5: environment configuration cannot accidentally be overwritten by Apply.
#[gpui::test]
fn ac_12_5_sync_setup_blocks_apply_during_an_environment_override(cx: &mut TestAppContext) {
    use gpui::AppContext;
    use utopia_sync::setup::Preferences;
    use utopia_ui::sync_setup::SyncSetup;
    let view = cx.new(|cx| SyncSetup::new("Demo".into(), false, cx));
    view.update(cx, |view, cx| {
        view.loaded(Preferences::default(), vec!["UTOPIA_SYNC_URL"], None, cx);
        view.finish("Ready".into(), cx);
        view.request(false, cx);
        assert!(!view.busy);
        assert_eq!(view.status, "Ready");
    });
}

/// §13.5 and §15.6: a load or an Apply completing while the user is composing a relay URL
/// or a secret waits for the input method instead of rewriting the field. A secret the
/// user typed before the request still clears when it settles.
#[gpui::test]
fn ac_13_5_sync_setup_fields_wait_for_the_input_method(cx: &mut TestAppContext) {
    use gpui::EntityInputHandler as _;
    use utopia_sync::setup::{Mode, Preferences};
    use utopia_ui::sync_setup::SyncSetup;
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let (view, cx) = cx.add_window_view(|_, cx| SyncSetup::new("Demo".into(), false, cx));
    let url = view.read_with(cx, |v, _| v.url.clone());
    let token = view.read_with(cx, |v, _| v.token.clone());
    let passphrase = view.read_with(cx, |v, _| v.passphrase.clone());

    // The saved preferences arrive while the user composes a relay URL.
    url.update_in(cx, |i, window, cx| {
        i.replace_and_mark_text_in_range(None, "にほ", None, window, cx)
    });
    view.update(cx, |v, cx| {
        v.loaded(
            Preferences {
                mode: Mode::Relay,
                url: "https://saved.example".into(),
                ..Default::default()
            },
            vec![],
            None,
            cx,
        )
    });
    assert_eq!(url.read_with(cx, |i, _| i.text().to_string()), "にほ");
    assert!(
        url.update_in(cx, |i, window, cx| i.marked_text_range(window, cx))
            .is_some(),
        "the load did not end the composition"
    );
    url.update_in(cx, |i, window, cx| {
        i.replace_text_in_range(None, "https://typed.example", window, cx)
    });
    assert_eq!(
        url.read_with(cx, |i, _| i.text().to_string()),
        "https://typed.example",
        "the user's commit wins over the stale load"
    );

    // Apply completes while the passphrase is being composed: it survives.
    passphrase.update_in(cx, |i, window, cx| {
        i.replace_and_mark_text_in_range(None, "にほ", None, window, cx)
    });
    view.update(cx, |v, cx| v.finish("Ready".into(), cx));
    assert_eq!(
        passphrase.read_with(cx, |i, _| i.text().to_string()),
        "にほ"
    );
    assert!(
        passphrase
            .update_in(cx, |i, window, cx| i.marked_text_range(window, cx))
            .is_some(),
        "finish did not end the composition"
    );
    passphrase.update_in(cx, |i, window, cx| {
        i.replace_text_in_range(None, "秘密", window, cx)
    });
    assert_eq!(
        passphrase.read_with(cx, |i, _| i.text().to_string()),
        "秘密",
        "the commit is newer than the request, so it stays for the next Apply"
    );

    // A secret submitted before the request is still cleared when the request settles.
    token.update_in(cx, |i, window, cx| {
        i.replace_text_in_range(None, "saved-token", window, cx)
    });
    view.update(cx, |v, cx| v.request(true, cx));
    view.update(cx, |v, cx| v.finish("Ready".into(), cx));
    assert_eq!(token.read_with(cx, |i, _| i.text().to_string()), "");
    assert_eq!(passphrase.read_with(cx, |i, _| i.text().to_string()), "");
}

/// Install the Assistants view the app would install for a graph, and collect the requests
/// it emits. Returns the view and the subscription that must outlive the test.
fn install_assistants(
    cx: &mut TestAppContext,
    graph: &std::path::Path,
    notice: Option<String>,
) -> (
    gpui::Entity<AssistantsSetup>,
    gpui::Subscription,
    Rc<RefCell<Vec<Access>>>,
) {
    let requests: Rc<RefCell<Vec<Access>>> = Rc::default();
    let sink = requests.clone();
    let (view, sub) = cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
        let view = cx.new(|cx| {
            AssistantsSetup::new(
                Access::default(),
                Bridge::Off,
                notice,
                graph.to_path_buf(),
                PathBuf::from("/Applications/Utopia.app/Contents/MacOS/utopia"),
                cx,
            )
        });
        let sub = cx.subscribe(&view, move |_, request: &Request, _| {
            sink.borrow_mut().push(request.access)
        });
        cx.set_global(AssistantsHandle(view.clone()));
        (view, sub)
    });
    (view, sub, requests)
}

/// MC-12: Settings → Assistants shows the level, the `when_closed` switch, the privacy
/// sentence and the bridge state, and a change is a request the app applies.
#[gpui::test]
fn mc_12_the_assistants_tab_shows_the_controls_and_requests_a_level(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let graph = dir.path().join("Notes.utopia");
    let (setup, _sub, requests) = install_assistants(cx, &graph, None);
    let path = dir.path().to_path_buf();
    let (_view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Assistants, window, cx));
    cx.simulate_resize(size(px(1100.), px(760.)));
    cx.run_until_parked();

    // The controls MC-12 asks for, drawn by the installed view (not the no-graph fallback).
    for id in [
        "settings-assistants-level-off",
        "settings-assistants-level-read",
        "settings-assistants-level-write",
        "settings-assistants-privacy",
        "settings-assistants-when-closed",
        "settings-assistants-bridge",
    ] {
        assert!(cx.debug_bounds(id).is_some(), "{id} is drawn");
    }
    for id in [
        "settings-assistants-copy-claude-code",
        "settings-assistants-copy-claude-desktop",
        "settings-assistants-copy-codex",
    ] {
        assert!(cx.debug_bounds(id).is_some(), "{id} is drawn");
    }
    assert_eq!(
        setup.read_with(cx, |v, _| v.bridge_line()),
        "The bridge is off."
    );

    // Off → Read is one request, and the control moves at once.
    let read = cx.debug_bounds("settings-assistants-level-read").unwrap();
    cx.simulate_click(read.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    assert_eq!(requests.borrow().len(), 1, "one change, one request");
    assert_eq!(requests.borrow()[0].level, Level::Read);
    assert_eq!(setup.read_with(cx, |v, _| v.access.level), Level::Read);

    // The switch is the second half of the same setting (MC-5).
    let closed = cx.debug_bounds("settings-assistants-when-closed").unwrap();
    cx.simulate_click(closed.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    assert_eq!(requests.borrow().len(), 2);
    assert_eq!(
        requests.borrow()[1],
        Access {
            level: Level::Read,
            when_closed: true
        }
    );

    // What the app reports back: the saved setting and the running bridge.
    setup.update(cx, |v, cx| {
        v.applied(
            Access {
                level: Level::Read,
                when_closed: true,
            },
            Bridge::Running("http://127.0.0.1:4321".into()),
            None,
            cx,
        )
    });
    cx.run_until_parked();
    assert_eq!(
        setup.read_with(cx, |v, _| v.bridge_line()),
        "The bridge runs at http://127.0.0.1:4321."
    );

    // A bad access file is Off and says so instead of pretending nothing was set.
    setup.update(cx, |v, cx| {
        v.applied(
            Access::default(),
            Bridge::Off,
            Some("assistant access is off: the file is malformed".into()),
            cx,
        )
    });
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("settings-assistants-notice").is_some(),
        "the notice is drawn"
    );
}

/// MC-12/D6 A: one copy control for each client, and the text is the entry of PR 4, with
/// this binary and this graph pinned (MC-13).
#[gpui::test]
fn mc_12_each_copy_control_copies_its_client_entry(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let graph = dir.path().join("Notes.utopia");
    let bin = PathBuf::from("/Applications/Utopia.app/Contents/MacOS/utopia");
    let (setup, _sub, _requests) = install_assistants(cx, &graph, None);
    let path = dir.path().to_path_buf();
    let (_view, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Assistants, window, cx));
    // Tall enough that all three client cards are inside the scroll viewport: only what is
    // painted can receive a click.
    cx.simulate_resize(size(px(1100.), px(1100.)));
    cx.run_until_parked();

    let entries = setup.read_with(cx, |v, _| v.entries());
    assert_eq!(entries.len(), 3, "Claude Code, Claude Desktop, Codex");
    for (client, text) in &entries {
        assert!(
            text.contains("/Applications/Utopia.app/Contents/MacOS/utopia"),
            "{} names this binary: {text}",
            client.name()
        );
        assert!(
            text.contains(&graph.display().to_string()),
            "{} pins the graph (MC-13): {text}",
            client.name()
        );
    }

    for (client, bounds_id, marker) in [
        (
            SetupClient::ClaudeCode,
            "settings-assistants-copy-claude-code",
            "claude mcp add",
        ),
        (
            SetupClient::ClaudeDesktop,
            "settings-assistants-copy-claude-desktop",
            "\"args\": [\"mcp\"",
        ),
        (
            SetupClient::Codex,
            "settings-assistants-copy-codex",
            "codex mcp add",
        ),
    ] {
        let copy = cx.debug_bounds(bounds_id).unwrap();
        cx.simulate_click(copy.center(), gpui::Modifiers::default());
        cx.run_until_parked();
        assert_eq!(setup.read_with(cx, |v, _| v.copied()), Some(client));
        let copied = cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .unwrap_or_default();
        assert_eq!(copied, client.entry(&bin, Some(&graph)));
        assert!(copied.contains(marker), "{client:?}: {copied}");
    }
}

fn open_sync_tab_with_log<'a>(
    cx: &'a mut TestAppContext,
    lines: &[serde_json::Value],
) -> (
    tempfile::TempDir,
    gpui::Entity<utopia_ui::sync_log::SyncLogView>,
    &'a mut gpui::VisualTestContext,
) {
    let dir = tempfile::tempdir().unwrap();
    let logs = dir.path().join("logs");
    if !lines.is_empty() {
        std::fs::create_dir_all(&logs).unwrap();
        let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
        std::fs::write(logs.join("sync.jsonl"), text).unwrap();
    }
    let log = utopia_sync::log::SyncLog::new(&logs, "key", "app");
    let view = cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
        let setup = cx.new(|cx| utopia_ui::sync_setup::SyncSetup::new("g".into(), true, cx));
        cx.set_global(utopia_ui::sync_setup::SetupHandle(setup));
        let view = cx.new(|_| utopia_ui::sync_log::SyncLogView::new(log));
        cx.set_global(utopia_ui::sync_log::SyncLogPanel(view.clone()));
        view
    });
    let path = dir.path().to_path_buf();
    let (_settings, cx) =
        cx.add_window_view(|window, cx| SettingsView::new(path, Tab::Sync, window, cx));
    cx.simulate_resize(size(px(1100.), px(2400.)));
    cx.run_until_parked();
    (dir, view, cx)
}

fn loaded_ts(
    view: &gpui::Entity<utopia_ui::sync_log::SyncLogView>,
    cx: &mut gpui::VisualTestContext,
) -> Vec<i64> {
    view.read_with(cx, |v, _| match v.lines() {
        utopia_ui::sync_log::Lines::Loaded(lines) => {
            lines.iter().map(|l| l["ts"].as_i64().unwrap()).collect()
        }
        _ => panic!("the log is not loaded"),
    })
}

#[gpui::test]
fn st_sync_log_lists_this_graphs_rounds_newest_first_and_copies_them(cx: &mut TestAppContext) {
    let cert = "transport: https://r.example/v1/graphs/g/manifest: Connection Failed: tls connection init failed: invalid peer certificate: certificate not valid for name \"r.example\"; certificate is only valid for DnsName(\"blockpage.example\")";
    let lines = [
        serde_json::json!({"ts": 1, "graph": "key", "source": "app", "outcome": "synced", "queued": 0, "waiting": [], "pushed": 2, "failed": []}),
        serde_json::json!({"ts": 2, "graph": "another", "source": "app", "outcome": "synced", "queued": 0, "waiting": []}),
        serde_json::json!({"ts": 3, "graph": "key", "source": "app", "outcome": "offline", "queued": 59, "waiting": [], "error": cert}),
    ];
    let (_dir, view, cx) = open_sync_tab_with_log(cx, &lines);

    assert_eq!(
        loaded_ts(&view, cx),
        vec![3, 1],
        "this graph's rounds, newest first"
    );
    assert!(cx.debug_bounds("settings-sync-log").is_some());
    assert!(cx.debug_bounds("settings-sync-log-error-0").is_some());
    assert!(
        cx.debug_bounds("settings-sync-log-hint-0").is_some(),
        "a certificate for another name gets a hint"
    );
    assert!(cx.debug_bounds("settings-sync-log-row-1").is_some());
    assert!(
        cx.debug_bounds("settings-sync-log-error-1").is_none(),
        "a synced round has no error line"
    );
    let error = cx.debug_bounds("settings-sync-log-error-0").unwrap();
    let card = cx.debug_bounds("settings-sync-log").unwrap();
    assert!(
        error.right() <= card.right() && error.size.height > px(20.),
        "the long error wraps inside the card: {error:?} in {card:?}"
    );

    let fresh = serde_json::json!({"ts": 4, "graph": "key", "source": "app", "outcome": "synced", "queued": 0, "waiting": [], "pushed": 1, "failed": []});
    cx.update(|_, cx| utopia_ui::sync_log::push(&fresh, cx));
    cx.run_until_parked();
    assert_eq!(
        loaded_ts(&view, cx),
        vec![4, 3, 1],
        "a round from the app joins the top"
    );

    let copy = cx.debug_bounds("settings-sync-log-copy").unwrap();
    cx.simulate_click(copy.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| v.copied()));
    let copied = cx
        .read_from_clipboard()
        .and_then(|item| item.text())
        .unwrap_or_default();
    let copied_ts: Vec<i64> = copied
        .lines()
        .map(|l| {
            serde_json::from_str::<serde_json::Value>(l).unwrap()["ts"]
                .as_i64()
                .unwrap()
        })
        .collect();
    assert_eq!(
        copied_ts,
        vec![1, 3, 4],
        "the copy is JSON lines, oldest first"
    );
}

#[gpui::test]
fn st_sync_log_says_when_there_are_no_rounds_yet(cx: &mut TestAppContext) {
    let (_dir, view, cx) = open_sync_tab_with_log(cx, &[]);
    assert!(loaded_ts(&view, cx).is_empty());
    assert!(cx.debug_bounds("settings-sync-log-empty").is_some());
    assert!(
        cx.debug_bounds("settings-sync-log-copy").is_none(),
        "nothing to copy, so no Copy"
    );
}
