use chrono::NaiveDate;
use gpui::{
    AppContext as _, Entity, EntityInputHandler as _, Modifiers, MouseButton, TestAppContext,
    VisualTestContext,
};
use utopia_core::{BlockId, BlockKind, PageId};
use utopia_store::Store;
use utopia_ui::actions::install_keymap;
use utopia_ui::app_state::AppState;
use utopia_ui::theme::Theme;
use utopia_ui::vim::Mode;
use utopia_ui::workspace::Workspace;

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 2).unwrap()
}

fn setup_seeded(
    cx: &mut TestAppContext,
    vim: bool,
    seed: impl FnOnce(&mut Store),
) -> (Entity<AppState>, Entity<Workspace>, &mut VisualTestContext) {
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
        if vim {
            utopia_ui::appearance::set_vim(cx, true, std::path::Path::new("")).unwrap();
        }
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

fn setup(cx: &mut TestAppContext) -> (Entity<AppState>, Entity<Workspace>, &mut VisualTestContext) {
    setup_seeded(cx, false, |_| {})
}

fn today_page(app: &Entity<AppState>, cx: &mut VisualTestContext) -> PageId {
    app.update(cx, |app, _| app.store.draft_daily(today()).unwrap())
}

fn blocks(
    app: &Entity<AppState>,
    page: &PageId,
    cx: &mut VisualTestContext,
) -> Vec<(String, BlockKind, bool, usize)> {
    app.update(cx, |app, _| {
        let st = app.store.page_state(page).unwrap();
        st.live_preorder()
            .into_iter()
            .map(|(id, depth)| {
                let b = st.block(&id).unwrap();
                (b.text.clone(), b.kind, b.checked, depth)
            })
            .collect()
    })
}

fn block(
    text: &str,
    kind: BlockKind,
    checked: bool,
    depth: usize,
) -> (String, BlockKind, bool, usize) {
    (text.into(), kind, checked, depth)
}

fn text_and_caret(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> (String, usize) {
    ws.update(cx, |w, cx| {
        let e = w.editor().read(cx);
        (e.field_text().to_string(), e.cursor())
    })
}

fn make_last_plain(app: &Entity<AppState>, page: &PageId, cx: &mut VisualTestContext) {
    app.update(cx, |app, _| {
        let last = app
            .store
            .page_state(page)
            .unwrap()
            .live_preorder()
            .last()
            .unwrap()
            .0
            .clone();
        app.store
            .set_block_kind(page, &last, BlockKind::Bullet, false)
            .unwrap();
    });
    cx.run_until_parked();
}

fn paste(text: &str, cx: &mut VisualTestContext) {
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.into()));
    cx.simulate_keystrokes("cmd-v");
    cx.run_until_parked();
}

#[gpui::test]
fn fr_2_13_typing_a_heading_marker_and_a_space_makes_a_heading(cx: &mut TestAppContext) {
    let (app, ws, cx) = setup(cx);
    let page = today_page(&app, cx);
    cx.simulate_input("### ");
    cx.run_until_parked();
    assert_eq!(
        blocks(&app, &page, cx),
        vec![block("", BlockKind::Heading(3), false, 0)]
    );
    assert_eq!(text_and_caret(&ws, cx), (String::new(), 0));
    cx.simulate_input("Summary");
    cx.run_until_parked();
    assert_eq!(
        blocks(&app, &page, cx),
        vec![block("Summary", BlockKind::Heading(3), false, 0)]
    );
}

#[gpui::test]
fn fr_2_12_one_undo_gives_the_typed_marker_back(cx: &mut TestAppContext) {
    let (app, ws, cx) = setup(cx);
    let page = today_page(&app, cx);
    cx.simulate_input("## ");
    cx.run_until_parked();
    assert_eq!(blocks(&app, &page, cx)[0].1, BlockKind::Heading(2));
    cx.simulate_keystrokes("cmd-z");
    cx.run_until_parked();
    assert_eq!(
        blocks(&app, &page, cx),
        vec![block("## ", BlockKind::Bullet, false, 0)]
    );
    assert_eq!(text_and_caret(&ws, cx), ("## ".into(), 3));
    cx.simulate_input("x");
    cx.run_until_parked();
    assert_eq!(
        blocks(&app, &page, cx),
        vec![block("## x", BlockKind::Bullet, false, 0)]
    );
}

#[gpui::test]
fn fr_2_13_every_marker_converts_a_plain_block(cx: &mut TestAppContext) {
    let (app, _ws, cx) = setup(cx);
    let page = today_page(&app, cx);
    for typed in ["# one", "[ ] two", "[x] three", "> four", "1. five"] {
        cx.simulate_input(typed);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        make_last_plain(&app, &page, cx);
    }
    cx.run_until_parked();
    let got: Vec<(String, BlockKind, bool)> = blocks(&app, &page, cx)
        .into_iter()
        .take(5)
        .map(|(t, k, c, _)| (t, k, c))
        .collect();
    assert_eq!(
        got,
        vec![
            ("one".into(), BlockKind::Heading(1), false),
            ("two".into(), BlockKind::Todo, false),
            ("three".into(), BlockKind::Todo, true),
            ("four".into(), BlockKind::Quote, false),
            ("five".into(), BlockKind::Numbered, false),
        ]
    );
}

#[gpui::test]
fn fr_2_15_hash_autocomplete_and_mid_text_markers_stay_text(cx: &mut TestAppContext) {
    let (app, ws, cx) = setup_seeded(cx, false, |s| {
        s.create_page("Alphabet").unwrap();
    });
    let page = today_page(&app, cx);
    cx.simulate_input("#Al");
    cx.run_until_parked();
    assert!(
        ws.update(cx, |w, cx| w
            .editor()
            .read(cx)
            .autocomplete()
            .captures_keys()),
        "`#Al` still offers the page"
    );
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_input(" and # not ## a heading");
    cx.run_until_parked();
    let b = &blocks(&app, &page, cx)[0];
    assert_eq!(b.1, BlockKind::Bullet);
    assert_eq!(b.0, "#Alphabet and # not ## a heading");
}

#[gpui::test]
fn fr_2_13_a_marker_in_a_block_of_another_kind_stays_text(cx: &mut TestAppContext) {
    let (app, _ws, cx) = setup(cx);
    let page = today_page(&app, cx);
    cx.simulate_input("> ");
    cx.run_until_parked();
    cx.simulate_input("## x");
    cx.run_until_parked();
    assert_eq!(
        blocks(&app, &page, cx),
        vec![block("## x", BlockKind::Quote, false, 0)]
    );
}

#[gpui::test]
fn ac_13_5_a_composed_space_does_not_convert(cx: &mut TestAppContext) {
    let (app, ws, cx) = setup(cx);
    let page = today_page(&app, cx);
    cx.simulate_input("#");
    cx.run_until_parked();
    let editor = ws.update(cx, |w, _| w.editor());
    editor.update_in(cx, |e, window, cx| {
        e.replace_and_mark_text_in_range(None, " ", None, window, cx)
    });
    cx.run_until_parked();
    assert_eq!(text_and_caret(&ws, cx).0, "# ");
    editor.update_in(cx, |e, window, cx| {
        e.replace_text_in_range(None, " ", window, cx)
    });
    cx.run_until_parked();
    assert_eq!(
        blocks(&app, &page, cx),
        vec![block("# ", BlockKind::Bullet, false, 0)]
    );
}

#[gpui::test]
fn fr_2_12_vim_insert_converts_and_the_run_stays_one_undo(cx: &mut TestAppContext) {
    let (app, ws, cx) = setup_seeded(cx, true, |_| {});
    let page = today_page(&app, cx);
    cx.simulate_keystrokes("i");
    cx.simulate_input("### Summary");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(
        ws.update(cx, |w, cx| w.editor().read(cx).vim().mode),
        Mode::Normal
    );
    assert_eq!(
        blocks(&app, &page, cx),
        vec![block("Summary", BlockKind::Heading(3), false, 0)]
    );
    cx.simulate_keystrokes("u");
    cx.run_until_parked();
    assert_eq!(
        blocks(&app, &page, cx),
        vec![block("", BlockKind::Bullet, false, 0)]
    );
}

#[gpui::test]
fn fr_2_10_pasted_markdown_gives_kinds_and_nesting(cx: &mut TestAppContext) {
    let (app, _ws, cx) = setup(cx);
    let page = today_page(&app, cx);
    paste(
        "### Summary\n- [ ] read it\n  - [x] part one\n> absurd\n1. first\n2. second\n```rust\nlet x = 1;\n# not a heading\n```\n",
        cx,
    );
    assert_eq!(
        blocks(&app, &page, cx),
        vec![
            block("Summary", BlockKind::Heading(3), false, 0),
            block("read it", BlockKind::Todo, false, 0),
            block("part one", BlockKind::Todo, true, 1),
            block("absurd", BlockKind::Quote, false, 0),
            block("first", BlockKind::Numbered, false, 0),
            block("second", BlockKind::Numbered, false, 0),
            block(
                "rust\nlet x = 1;\n# not a heading",
                BlockKind::Code,
                false,
                0
            ),
        ]
    );
    cx.simulate_keystrokes("cmd-z");
    cx.run_until_parked();
    assert_eq!(
        blocks(&app, &page, cx),
        vec![block("", BlockKind::Bullet, false, 0)]
    );
}

#[gpui::test]
fn fr_2_10_one_pasted_heading_line_makes_an_empty_block_a_heading(cx: &mut TestAppContext) {
    let (app, ws, cx) = setup(cx);
    let page = today_page(&app, cx);
    paste("### Summary", cx);
    assert_eq!(
        blocks(&app, &page, cx),
        vec![block("Summary", BlockKind::Heading(3), false, 0)]
    );
    assert_eq!(text_and_caret(&ws, cx), ("Summary".into(), 7));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    make_last_plain(&app, &page, cx);
    cx.simulate_input("ab");
    cx.simulate_keystrokes("left");
    paste("## mid", cx);
    assert_eq!(
        blocks(&app, &page, cx)[1],
        block("a## midb", BlockKind::Bullet, false, 0),
        "a line pasted into text stays inline"
    );
}

#[gpui::test]
fn fr_2_10_a_code_block_keeps_a_pasted_outline_literal(cx: &mut TestAppContext) {
    let (app, _ws, cx) = setup(cx);
    let page = today_page(&app, cx);
    cx.simulate_input("sh");
    cx.run_until_parked();
    let id = app.update(cx, |app, _| {
        app.store.page_state(&page).unwrap().live_roots()[0].clone()
    });
    app.update(cx, |app, _| {
        app.store
            .set_block_kind(&page, &id, BlockKind::Code, false)
            .unwrap()
    });
    cx.run_until_parked();
    paste("\n### keep\n- [ ] me\n", cx);
    assert_eq!(
        blocks(&app, &page, cx),
        vec![block("sh\n### keep\n- [ ] me", BlockKind::Code, false, 0)]
    );
}

fn bullet_center(block: &BlockId, cx: &mut VisualTestContext) -> gpui::Point<gpui::Pixels> {
    let selector = Box::leak(format!("bullet-{block}").into_boxed_str());
    cx.debug_bounds(selector)
        .expect("the block's bullet")
        .center()
}

#[gpui::test]
fn fr_2_20_heading_3_from_the_block_menu_repairs_a_literal_marker(cx: &mut TestAppContext) {
    let (app, ws, cx) = setup(cx);
    let (page, id) = app.update(cx, |app, _| {
        let page = app.store.create_page("The Myth of Sisyphus").unwrap();
        let id = app
            .store
            .append_outline(&page, None, &[(0, "### Summary".into())])
            .unwrap()
            .remove(0);
        (page, id)
    });
    ws.update_in(cx, |w, window, cx| {
        w.open(page.clone(), None, None, false, window, cx)
    });
    cx.run_until_parked();
    let at = bullet_center(&id, cx);
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
    cx.run_until_parked();
    let item = cx
        .debug_bounds("block-menu-heading-3")
        .expect("menu item is visible");
    cx.simulate_click(item.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(
        blocks(&app, &page, cx),
        vec![block("Summary", BlockKind::Heading(3), false, 0)]
    );
    cx.simulate_keystrokes("cmd-z");
    cx.run_until_parked();
    assert_eq!(
        blocks(&app, &page, cx),
        vec![block("### Summary", BlockKind::Bullet, false, 0)]
    );
}
