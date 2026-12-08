use chrono::NaiveDate;
use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use utopia_store::Store;
use utopia_ui::actions::install_keymap;
use utopia_ui::app_state::AppState;
use utopia_ui::theme::Theme;
use utopia_ui::workspace::Workspace;

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 2).unwrap()
}

fn setup(
    cx: &mut TestAppContext,
    seed: impl FnOnce(&mut Store),
) -> (Entity<AppState>, Entity<Workspace>, &mut VisualTestContext) {
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let mut store = Store::open_in_memory().unwrap();
    store.set_today(Some(today()));
    seed(&mut store);
    let app = cx.new(|_| AppState::new(store));
    let app2 = app.clone();
    let (ws, cx) = cx.add_window_view(|window, cx| Workspace::new(app2, window, cx));
    ws.update_in(cx, |w, window, cx| w.open_launch_page(window, cx));
    cx.run_until_parked();
    (app, ws, cx)
}

fn journal_template(store: &mut Store) {
    let t = store.create_page("templates/journal").unwrap();
    let b = store.ensure_first_block(&t).unwrap();
    store
        .set_block_text(&t, &b, "Intention for today", None, None)
        .unwrap();
    store.commit_block(&t, &b).unwrap();
    store.sync_index().unwrap();
}

fn day_texts(app: &Entity<AppState>, d: NaiveDate, cx: &mut VisualTestContext) -> Vec<String> {
    app.update(cx, |app, _| {
        app.store.sync_index().unwrap();
        let page = app
            .store
            .find_page(&utopia_core::date::iso(d))
            .unwrap()
            .expect("the day is a page");
        let st = app.store.page_state(&page).unwrap();
        st.live_roots()
            .iter()
            .filter_map(|id| st.block(id).map(|b| b.text.clone()))
            .collect()
    })
}

fn daily_count(app: &Entity<AppState>, cx: &mut VisualTestContext) -> usize {
    app.update(cx, |app, _| {
        app.store.sync_index().unwrap();
        app.store
            .list_pages(true)
            .unwrap()
            .iter()
            .filter(|p| p.is_daily())
            .count()
    })
}

/// P1 journal template, FR-1.2: a day made with Quick jump's "Create" opens the way a day
/// picked in the calendar does: filled from `templates/journal`, and written only by the
/// first keystroke.
#[gpui::test]
fn quick_jump_create_of_a_day_fills_it_from_the_journal_template(cx: &mut TestAppContext) {
    let (app, ws, cx) = setup(cx, journal_template);
    let day = NaiveDate::from_ymd_opt(2026, 11, 9).unwrap();
    cx.simulate_keystrokes("escape cmd-k");
    cx.run_until_parked();
    cx.simulate_input("2026-11-09");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();

    let shown = ws
        .update(cx, |w, cx| w.main_page(cx))
        .expect("a page is open");
    let shown_date = app.update(cx, |app, _| {
        app.store.page_state(&shown).unwrap().meta.daily_date
    });
    assert_eq!(shown_date, Some(day), "the open page is the day");
    assert_eq!(daily_count(&app, cx), 0, "opening the day writes nothing");

    cx.simulate_input("filled in later");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    let texts = day_texts(&app, day, cx).join("\n");
    assert!(
        texts.contains("Intention for today"),
        "the day is filled from the template: {texts:?}"
    );
    assert!(
        texts.contains("filled in later"),
        "the typed text is kept: {texts:?}"
    );
}

/// DESIGN.md §3.8: "First mentioned" gives the date a page was made. A day's title is its
/// date, and a day opened ahead of time is made today, so a day page does not show it.
#[gpui::test]
fn a_day_page_has_no_first_mentioned_date(cx: &mut TestAppContext) {
    let (_app, _ws, cx) = setup(cx, |_| {});
    cx.simulate_keystrokes("escape cmd-shift-t");
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("properties-bar").is_some(),
        "the day's properties bar is drawn"
    );
    assert!(
        cx.debug_bounds("first-mentioned").is_none(),
        "a day page shows no first mentioned date"
    );
}

/// DESIGN.md §3.8: a page that is not a day keeps its "First mentioned" date.
#[gpui::test]
fn a_page_keeps_its_first_mentioned_date(cx: &mut TestAppContext) {
    let (_app, _ws, cx) = setup(cx, |_| {});
    cx.simulate_keystrokes("escape cmd-k");
    cx.run_until_parked();
    cx.simulate_input("Reading log");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(cx.debug_bounds("first-mentioned").is_some());
}

/// FR-4.14: "Redirect link to…" still points an unresolved link at a date typed into
/// "Create", now that "Create" on a date opens the day by date.
#[gpui::test]
fn redirect_to_a_typed_date_links_to_that_day(cx: &mut TestAppContext) {
    let (app, ws, cx) = setup(cx, |_| {});
    let page = app.update(cx, |app, _| {
        let p = app.store.create_page("Drafting").unwrap();
        let b = app.store.ensure_first_block(&p).unwrap();
        app.store
            .set_block_text(&p, &b, "ask [[Ana Lovelace]] about it", None, None)
            .unwrap();
        app.store.commit_block(&p, &b).unwrap();
        let ana = app.store.find_page("Ana Lovelace").unwrap().unwrap();
        app.store.delete_page(&ana).unwrap();
        app.store.sync_index().unwrap();
        p
    });
    ws.update_in(cx, |w, window, cx| {
        w.open(page.clone(), None, None, false, window, cx)
    });
    cx.simulate_keystrokes("escape cmd-shift-\\");
    cx.run_until_parked();
    let tab = cx.debug_bounds("tab-un").expect("the Unresolved tab");
    cx.simulate_click(tab.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    let redirect = cx
        .debug_bounds("unresolved-redirect-0")
        .expect("the row offers Redirect");
    cx.simulate_click(redirect.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    cx.simulate_input("2026-11-09");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    app.update(cx, |app, _| {
        app.store.sync_index().unwrap();
        assert!(
            app.store.unresolved_refs(&page).unwrap().is_empty(),
            "the link points at the day now"
        );
        assert!(app.store.find_page("2026-11-09").unwrap().is_some());
    });
}
