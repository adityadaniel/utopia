use chrono::NaiveDate;
use gpui::{AppContext as _, Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext};
use utopia_core::{BlockId, BlockKind, Command, PageId};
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

fn seed_outline(store: &mut Store, lines: &[(&str, usize)]) -> (PageId, Vec<BlockId>) {
    let (page, first) = store.open_daily(today()).unwrap();
    store
        .set_block_text(&page, &first, lines[0].0, None, None)
        .unwrap();
    store.commit_block(&page, &first).unwrap();
    let mut ids = vec![first];
    let mut path: Vec<BlockId> = vec![ids[0].clone()];
    for (text, depth) in &lines[1..] {
        let id = BlockId::new();
        let parent = (*depth > 0).then(|| path[depth - 1].clone());
        let after = path.get(*depth).cloned();
        store
            .execute(
                &page,
                vec![Command::InsertBlock {
                    id: id.clone(),
                    parent,
                    after,
                    text: (*text).to_string(),
                    kind: BlockKind::Bullet,
                }],
                Default::default(),
            )
            .unwrap();
        path.truncate(*depth);
        path.push(id.clone());
        ids.push(id);
    }
    (page, ids)
}

fn texts(app: &Entity<AppState>, page: &PageId, cx: &mut VisualTestContext) -> Vec<String> {
    app.update(cx, |app, _| {
        let st = app.store.page_state(page).unwrap();
        st.live_preorder()
            .into_iter()
            .map(|(id, _)| st.block(&id).unwrap().text.clone())
            .collect()
    })
}

fn selection(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<Vec<BlockId>> {
    ws.update(cx, |w, cx| {
        w.main_view()
            .read(cx)
            .block_selection()
            .map(|(_, rows)| rows)
    })
}

fn target(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<BlockId> {
    ws.update(cx, |w, cx| {
        w.editor().read(cx).target().map(|t| t.block.clone())
    })
}

fn clipboard(cx: &mut VisualTestContext) -> String {
    cx.read_from_clipboard()
        .and_then(|item| item.text())
        .unwrap_or_default()
}

fn keys(cx: &mut VisualTestContext, k: &str) {
    cx.simulate_keystrokes(k);
    cx.run_until_parked();
}

#[gpui::test]
fn fr_2_21_shift_down_at_the_end_of_a_block_selects_whole_blocks(cx: &mut TestAppContext) {
    let mut seeded = None;
    let (_app, ws, cx) = setup(cx, |s| {
        seeded = Some(seed_outline(s, &[("alpha", 0), ("beta", 0), ("gamma", 0)]))
    });
    let (_, ids) = seeded.unwrap();
    assert_eq!(target(&ws, cx), Some(ids[0].clone()));
    keys(cx, "end");
    keys(cx, "shift-down");
    assert_eq!(selection(&ws, cx), Some(ids[..2].to_vec()));
    assert_eq!(target(&ws, cx), None, "the selection holds no caret");
    keys(cx, "shift-down");
    assert_eq!(selection(&ws, cx), Some(ids.clone()));
    keys(cx, "shift-up");
    assert_eq!(selection(&ws, cx), Some(ids[..2].to_vec()));
    keys(cx, "cmd-c");
    assert_eq!(clipboard(cx), "- alpha\n- beta\n");
    keys(cx, "escape");
    assert_eq!(selection(&ws, cx), None);
}

#[gpui::test]
fn fr_2_21_the_selected_rows_carry_the_selection_fill(cx: &mut TestAppContext) {
    let (_app, _ws, cx) = setup(cx, |s| {
        seed_outline(s, &[("alpha", 0), ("beta", 0), ("gamma", 0)]);
    });
    keys(cx, "end");
    keys(cx, "shift-down");
    let filled = (0..40)
        .filter(|ix| {
            cx.debug_bounds(format!("row-selected-{ix}").leak())
                .is_some()
        })
        .count();
    assert_eq!(filled, 2);
}

#[gpui::test]
fn fr_2_11_a_selected_parent_copies_its_subtree_as_nested_markdown(cx: &mut TestAppContext) {
    let mut seeded = None;
    let (_app, ws, cx) = setup(cx, |s| {
        seeded = Some(seed_outline(s, &[("p", 0), ("c1", 1), ("c2", 1), ("q", 0)]))
    });
    let (_, ids) = seeded.unwrap();
    keys(cx, "end");
    keys(cx, "shift-down");
    assert_eq!(selection(&ws, cx), Some(ids[..3].to_vec()));
    keys(cx, "shift-down");
    assert_eq!(
        selection(&ws, cx),
        Some(ids.clone()),
        "the children are skipped"
    );
    keys(cx, "shift-up");
    assert_eq!(selection(&ws, cx), Some(ids[..3].to_vec()));
    keys(cx, "cmd-c");
    assert_eq!(clipboard(cx), "- p\n  - c1\n  - c2\n");
}

#[gpui::test]
fn fr_2_21_shift_up_at_the_start_of_a_block_selects_upwards(cx: &mut TestAppContext) {
    let mut seeded = None;
    let (_app, ws, cx) = setup(cx, |s| {
        seeded = Some(seed_outline(s, &[("alpha", 0), ("beta", 0)]))
    });
    let (_, ids) = seeded.unwrap();
    keys(cx, "down");
    assert_eq!(target(&ws, cx), Some(ids[1].clone()));
    keys(cx, "end");
    keys(cx, "shift-up");
    assert!(
        selection(&ws, cx).is_none(),
        "first the text to the block start"
    );
    keys(cx, "shift-up");
    assert_eq!(selection(&ws, cx), Some(ids.clone()));
}

#[gpui::test]
fn fr_2_21_backspace_deletes_the_selection_in_one_undo_step(cx: &mut TestAppContext) {
    let mut seeded = None;
    let (app, ws, cx) = setup(cx, |s| {
        seeded = Some(seed_outline(s, &[("alpha", 0), ("beta", 0), ("gamma", 0)]))
    });
    let (page, ids) = seeded.unwrap();
    keys(cx, "end");
    keys(cx, "shift-down");
    keys(cx, "backspace");
    assert_eq!(texts(&app, &page, cx), vec!["gamma"]);
    assert_eq!(selection(&ws, cx), None);
    assert_eq!(target(&ws, cx), Some(ids[2].clone()));
    keys(cx, "escape");
    keys(cx, "cmd-z");
    assert_eq!(texts(&app, &page, cx), vec!["alpha", "beta", "gamma"]);
}

#[gpui::test]
fn fr_2_21_cut_copies_then_deletes(cx: &mut TestAppContext) {
    let mut seeded = None;
    let (app, _ws, cx) = setup(cx, |s| {
        seeded = Some(seed_outline(s, &[("alpha", 0), ("beta", 1), ("gamma", 0)]))
    });
    let (page, _) = seeded.unwrap();
    keys(cx, "end");
    keys(cx, "shift-down");
    keys(cx, "cmd-x");
    assert_eq!(clipboard(cx), "- alpha\n  - beta\n");
    assert_eq!(texts(&app, &page, cx), vec!["gamma"]);
    keys(cx, "escape");
    keys(cx, "cmd-z");
    assert_eq!(texts(&app, &page, cx), vec!["alpha", "beta", "gamma"]);
}

#[gpui::test]
fn fr_2_21_select_all_twice_selects_every_block(cx: &mut TestAppContext) {
    let mut seeded = None;
    let (_app, ws, cx) = setup(cx, |s| {
        seeded = Some(seed_outline(s, &[("alpha", 0), ("beta", 1), ("gamma", 0)]))
    });
    let (_, ids) = seeded.unwrap();
    keys(cx, "cmd-a");
    assert_eq!(selection(&ws, cx), None, "the first one selects the text");
    keys(cx, "cmd-a");
    assert_eq!(selection(&ws, cx), Some(ids));
}

#[gpui::test]
fn fr_2_21_shift_click_selects_from_the_edited_block(cx: &mut TestAppContext) {
    let mut seeded = None;
    let (_app, ws, cx) = setup(cx, |s| {
        seeded = Some(seed_outline(s, &[("alpha", 0), ("beta", 0), ("gamma", 0)]))
    });
    let (_, ids) = seeded.unwrap();
    let gamma = cx
        .debug_bounds(format!("text-{}", ids[2].0).leak())
        .expect("gamma is drawn");
    cx.simulate_click(gamma.center(), Modifiers::shift());
    cx.run_until_parked();
    assert_eq!(selection(&ws, cx), Some(ids.clone()));
    keys(cx, "cmd-c");
    assert_eq!(clipboard(cx), "- alpha\n- beta\n- gamma\n");
}

#[gpui::test]
fn fr_2_21_dragging_from_one_block_into_another_selects_both(cx: &mut TestAppContext) {
    let mut seeded = None;
    let (_app, ws, cx) = setup(cx, |s| {
        seeded = Some(seed_outline(s, &[("alpha", 0), ("beta", 0), ("gamma", 0)]))
    });
    let (_, ids) = seeded.unwrap();
    keys(cx, "escape");
    let beta = cx
        .debug_bounds(format!("text-{}", ids[1].0).leak())
        .expect("beta is drawn");
    let gamma = cx
        .debug_bounds(format!("text-{}", ids[2].0).leak())
        .expect("gamma is drawn");
    cx.simulate_mouse_down(beta.center(), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    cx.simulate_mouse_move(gamma.center(), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    cx.simulate_mouse_up(gamma.center(), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(selection(&ws, cx), Some(ids[1..].to_vec()));
    keys(cx, "cmd-c");
    assert_eq!(clipboard(cx), "- beta\n- gamma\n");
}

#[gpui::test]
fn fr_2_21_editing_another_block_ends_the_selection(cx: &mut TestAppContext) {
    let mut seeded = None;
    let (_app, ws, cx) = setup(cx, |s| {
        seeded = Some(seed_outline(s, &[("alpha", 0), ("beta", 0), ("gamma", 0)]))
    });
    let (_, ids) = seeded.unwrap();
    keys(cx, "end");
    keys(cx, "shift-down");
    assert!(selection(&ws, cx).is_some());
    let gamma = cx
        .debug_bounds(format!("text-{}", ids[2].0).leak())
        .expect("gamma is drawn");
    cx.simulate_click(gamma.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(selection(&ws, cx), None);
    assert_eq!(target(&ws, cx), Some(ids[2].clone()));
}

#[gpui::test]
fn fr_2_21_select_all_in_a_zoomed_block_keeps_the_zoom_root(cx: &mut TestAppContext) {
    let mut seeded = None;
    let (app, ws, cx) = setup(cx, |s| {
        seeded = Some(seed_outline(s, &[("p", 0), ("c1", 1), ("c2", 1), ("q", 0)]))
    });
    let (page, ids) = seeded.unwrap();
    keys(cx, "cmd-alt-down");
    keys(cx, "cmd-a");
    keys(cx, "cmd-a");
    assert_eq!(selection(&ws, cx), Some(ids[1..3].to_vec()));
    keys(cx, "backspace");
    assert_eq!(texts(&app, &page, cx), vec!["p", "q"]);
}

#[gpui::test]
fn fr_2_21_a_selection_survives_the_window_going_inactive(cx: &mut TestAppContext) {
    let mut seeded = None;
    let (_app, ws, cx) = setup(cx, |s| {
        seeded = Some(seed_outline(s, &[("alpha", 0), ("beta", 0)]))
    });
    let (_, ids) = seeded.unwrap();
    keys(cx, "end");
    keys(cx, "shift-down");
    cx.deactivate_window();
    cx.run_until_parked();
    assert_eq!(selection(&ws, cx), Some(ids));
    keys(cx, "cmd-c");
    assert_eq!(clipboard(cx), "- alpha\n- beta\n");
}

#[gpui::test]
fn fr_2_21_dragging_from_the_block_being_edited_selects_blocks(cx: &mut TestAppContext) {
    let mut seeded = None;
    let (_app, ws, cx) = setup(cx, |s| {
        seeded = Some(seed_outline(s, &[("alpha", 0), ("beta", 0), ("gamma", 0)]))
    });
    let (_, ids) = seeded.unwrap();
    assert_eq!(target(&ws, cx), Some(ids[0].clone()));
    let alpha = cx
        .debug_bounds(format!("text-{}", ids[0].0).leak())
        .or_else(|| cx.debug_bounds("block-editor"))
        .expect("alpha is drawn");
    let beta = cx
        .debug_bounds(format!("text-{}", ids[1].0).leak())
        .expect("beta is drawn");
    cx.simulate_mouse_down(alpha.center(), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    cx.simulate_mouse_move(beta.center(), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    cx.simulate_mouse_up(beta.center(), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(selection(&ws, cx), Some(ids[..2].to_vec()));
}

#[gpui::test]
fn fr_2_21_a_hover_after_a_block_drag_selects_no_text(cx: &mut TestAppContext) {
    let mut seeded = None;
    let (_app, ws, cx) = setup(cx, |s| {
        seeded = Some(seed_outline(
            s,
            &[("alpha", 0), ("beta", 0), ("gamma long text", 0)],
        ))
    });
    let (_, ids) = seeded.unwrap();
    let alpha = cx
        .debug_bounds("block-editor")
        .expect("alpha is being edited");
    let beta = cx
        .debug_bounds(format!("text-{}", ids[1].0).leak())
        .expect("beta is drawn");
    cx.simulate_mouse_down(alpha.center(), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    cx.simulate_mouse_move(beta.center(), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    cx.simulate_mouse_up(beta.center(), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(selection(&ws, cx), Some(ids[..2].to_vec()));
    keys(cx, "backspace");
    assert_eq!(target(&ws, cx), Some(ids[2].clone()));
    let gamma = cx
        .debug_bounds("block-editor")
        .expect("gamma is being edited");
    cx.simulate_mouse_move(gamma.center(), None, Modifiers::default());
    cx.run_until_parked();
    let sel = ws.update(cx, |w, cx| w.editor().read(cx).selection());
    assert!(sel.is_empty(), "a hover selected {sel:?}");
}
