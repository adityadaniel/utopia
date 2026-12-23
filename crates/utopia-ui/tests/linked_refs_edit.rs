mod linked_refs;

use gpui::{Modifiers, TestAppContext};
use linked_refs::*;
use utopia_core::BlockId;

#[gpui::test]
fn ac_le_3_a_click_on_a_reference_text_edits_the_source_block_in_place(cx: &mut TestAppContext) {
    let mut env = setup(cx, "[[Ana]]");
    env.open_ana();
    let ana = Some(env.seeded.ana.clone());
    let (notes, ask) = (env.seeded.notes.clone(), env.seeded.ask.clone());
    let before = env.set_up_reference_context();
    let outline = env.outline();

    let (ix, body) = env.newest(|ix| format!("hit-body-{ix}"));
    env.click_at(end_of_line(body), Modifiers::default());
    assert_eq!(
        env.editing(),
        Some((notes.clone(), ask.clone(), ASK.len())),
        "the editor is on the source block, the caret after the last character, raw markup counted"
    );
    assert!(
        env.drawn(format!("hit-ring-{ix}")).is_some(),
        "the edited text sits in the edit ring"
    );
    assert_eq!(env.main_page(), ana, "the click did not navigate");
    assert_eq!(env.context(), before, "the context stays (LE-4)");

    env.type_text("x");
    env.keys("tab shift-tab");
    assert_eq!(
        env.outline(),
        outline,
        "Tab and Shift+Tab write no structure in a reference (LE-7)"
    );
    env.keys("escape");
    assert_eq!(env.editing(), None, "Escape ends the edit");
    assert_eq!(
        env.text(&ask),
        format!("{ASK}x"),
        "the source page holds the typed x"
    );
    assert_eq!(env.main_page(), ana, "the edit did not navigate");
    assert_eq!(
        env.context(),
        before,
        "the context stays after the edit (LE-4)"
    );
    assert_eq!(
        env.frame_queries(),
        0,
        "no frame read reference children (rule 10)"
    );

    env.undo();
    assert_eq!(env.text(&ask), ASK, "Cmd+Z restores the block in one step");
    assert_eq!(env.main_page(), ana);
}

#[gpui::test]
fn ac_le_3_a_click_on_an_inline_child_edits_the_child(cx: &mut TestAppContext) {
    let mut env = setup(cx, "[[Ana]]");
    env.open_ana();
    let ana = Some(env.seeded.ana.clone());
    let (notes, pack) = (env.seeded.notes.clone(), env.seeded.pack.clone());

    let (ix, text) = env.find(|ix| format!("hit-child-body-{ix}-1"));
    env.click_at(end_of_line(text), Modifiers::default());
    assert_eq!(env.editing(), Some((notes, pack.clone(), "Pack".len())));
    assert!(env.drawn(format!("hit-child-ring-{ix}-1")).is_some());
    env.type_text("ed");
    env.keys("escape");
    assert_eq!(env.text(&pack), "Packed");
    assert_eq!(env.main_page(), ana);
    env.undo();
    assert_eq!(env.text(&pack), "Pack");
}

#[gpui::test]
fn le_1_the_bullet_opens_and_shift_click_on_the_text_opens_the_sidebar(cx: &mut TestAppContext) {
    let mut env = setup(cx, "[[Ana]]");
    env.open_ana();
    let ana = Some(env.seeded.ana.clone());

    let (_, text) = env.find(|ix| format!("hit-body-{ix}"));
    env.click_at(text.center(), Modifiers::shift());
    assert_eq!(env.main_page(), ana, "Shift+Click keeps the column");
    assert_eq!(env.editing(), None, "Shift+Click does not edit");

    let (_, bullet) = env.find(|ix| format!("hit-child-bullet-{ix}-1"));
    env.click(bullet);
    assert_eq!(
        env.main_page(),
        Some(env.seeded.notes.clone()),
        "the bullet opens the source page"
    );
}

#[gpui::test]
fn ac_le_9_deleting_the_link_mid_edit_keeps_the_row_and_every_keystroke(cx: &mut TestAppContext) {
    let mut env = setup(cx, "[[Ana]]");
    env.open_ana();
    let (notes, ask) = (env.seeded.notes.clone(), env.seeded.ask.clone());
    assert!(env.shown().contains(&ask));
    env.scroll_main(-600.);
    env.scroll_main(-600.);

    let (_, body) = env.newest(|ix| format!("hit-body-{ix}"));
    env.click_at(end_of_line(body), Modifiers::default());
    assert_eq!(env.editing().map(|e| e.1), Some(ask.clone()));
    env.keys("cmd-a");
    env.type_text("Ask about relay quota");
    env.idle_flush();
    assert_eq!(
        env.editing().map(|e| (e.0, e.1)),
        Some((notes.clone(), ask.clone())),
        "the editor stays open across the flush and the index refresh"
    );
    assert!(
        env.shown().contains(&ask),
        "the edited row stays although it no longer links here"
    );
    env.type_text("x");
    env.type_text("y");
    env.type_text("z");
    env.idle_flush();
    assert_eq!(env.editing().map(|e| e.1), Some(ask.clone()));
    assert_eq!(
        env.text(&ask),
        "Ask about relay quotaxyz",
        "no keystroke was lost"
    );
    assert!(env.shown().contains(&ask), "the row is still in the panel");

    env.keys("escape");
    env.idle_flush();
    assert_eq!(env.editing(), None);
    assert!(
        !env.shown().contains(&ask),
        "after the edit ends, the refresh drops the row"
    );

    for _ in 0..4 {
        if env.text(&ask).contains("[[Ana]]") {
            break;
        }
        env.undo();
    }
    env.idle_flush();
    assert_eq!(env.text(&ask), ASK, "Cmd+Z brings the link back");
    assert!(env.shown().contains(&ask), "and the row with it");
}

impl Env<'_> {
    fn edit_the_last_reference(&mut self) -> BlockId {
        self.scroll_main(-600.);
        self.scroll_main(-600.);
        let (_, body) = self.newest(|ix| format!("hit-body-{ix}"));
        self.click_at(end_of_line(body), Modifiers::default());
        let ask = self.seeded.ask.clone();
        assert_eq!(self.editing().map(|e| e.1), Some(ask.clone()));
        self.scroll_main(3000.);
        self.scroll_main(3000.);
        assert_eq!(
            self.context().scroll,
            (0, 0.),
            "the column is back at the top, the edited row far out of view"
        );
        ask
    }

    fn palette_open(&mut self) -> bool {
        self.ws.update(self.cx, |w, _| w.jump_palette().is_some())
    }
}

#[gpui::test]
fn ac_le_10_an_edited_reference_scrolled_out_of_view_keeps_its_keys(cx: &mut TestAppContext) {
    let mut env = setup(cx, "[[Ana]]");
    env.open_ana();
    let ask = env.edit_the_last_reference();

    env.type_text("x");
    assert_eq!(env.text(&ask), format!("{ASK}x"), "typing still reaches it");
    env.undo();
    assert_eq!(env.text(&ask), ASK, "Cmd+Z still acts");
    assert_eq!(env.editing().map(|e| e.1), Some(ask.clone()));
    env.keys("escape");
    assert_eq!(env.editing(), None, "Escape still ends the edit");
    assert_eq!(env.frame_queries(), 0, "no frame read reference children");

    let ask = env.edit_the_last_reference();
    assert!(!env.palette_open());
    env.keys("cmd-k");
    assert!(env.palette_open(), "Cmd+K still opens Quick Jump");
    assert_eq!(env.text(&ask), ASK);
}

impl Env<'_> {
    fn in_feed(&mut self) -> bool {
        self.ws
            .update(self.cx, |w, cx| w.main_view().read(cx).is_journal())
    }

    fn sticky_day(&mut self) -> Option<chrono::NaiveDate> {
        self.ws
            .update(self.cx, |w, cx| w.main_view().read(cx).sticky_day())
    }
}

#[gpui::test]
fn ac_le_3_a_reference_in_the_feed_edits_in_place(cx: &mut TestAppContext) {
    let mut env = setup(cx, DAY_LINK);
    assert!(env.in_feed(), "the launch view is the Daily Notes feed");
    let (day, call) = env.seeded.call.clone().unwrap();
    let before = env.context();

    let (ix, body) = env.find(|ix| format!("hit-body-{ix}"));
    env.click_at(end_of_line(body), Modifiers::default());
    assert_eq!(
        env.editing(),
        Some((day.clone(), call.clone(), CALL.len())),
        "the scheduled reference from yesterday is edited in today's panel"
    );
    assert!(env.drawn(format!("hit-ring-{ix}")).is_some());
    assert!(env.in_feed(), "the click did not leave the feed");
    env.type_text("x");
    assert_eq!(
        env.text_on(&day, &call),
        format!("{CALL}x"),
        "the typed x is on yesterday's block"
    );
    env.keys("escape");
    assert_eq!(env.editing(), None);
    assert!(env.in_feed());
    assert_eq!(env.context(), before, "the feed's context stays (LE-4)");
    env.undo();
    assert_eq!(env.text_on(&day, &call), CALL);
}

#[gpui::test]
fn ac_le_3_a_reference_edits_in_place_under_the_pinned_day(cx: &mut TestAppContext) {
    let mut env = setup(cx, DAY_LINK);
    env.scroll_main(-160.);
    assert_eq!(env.sticky_day(), Some(today()), "today's header is pinned");
    let before = env.context();
    let pack = env.seeded.pack.clone();

    let (_, text) = env.find(|ix| format!("hit-child-body-{ix}-1"));
    env.click_at(end_of_line(text), Modifiers::default());
    assert_eq!(env.editing().map(|e| e.1), Some(pack.clone()));
    assert_eq!(env.sticky_day(), Some(today()), "the day stays pinned");
    env.type_text("ed");
    env.keys("escape");
    assert_eq!(env.text(&pack), "Packed");
    assert!(env.in_feed());
    assert_eq!(env.context(), before, "the scroll stays (LE-4)");
}

#[gpui::test]
fn ac_le_11_the_sidebar_text_click_still_opens_the_page(cx: &mut TestAppContext) {
    let mut env = setup(cx, "[[Ana]]");
    env.open_ana();
    env.keys("escape cmd-shift-\\");
    let (ix, text) = env.find(|ix| format!("ref-block-body-{ix}"));
    env.click(text);
    assert_eq!(
        env.main_page(),
        Some(env.seeded.notes.clone()),
        "the sidebar's text click opens the source page (LE-10)"
    );
    assert!(
        env.drawn(format!("ref-block-ring-{ix}")).is_none(),
        "the sidebar never draws the edit ring"
    );
}

#[gpui::test]
fn le_11_the_bench_entry_edits_a_shown_reference_in_place(cx: &mut TestAppContext) {
    let mut env = setup(cx, "[[Ana]]");
    env.open_ana();
    let ana = Some(env.seeded.ana.clone());
    let (notes, ask) = (env.seeded.notes.clone(), env.seeded.ask.clone());
    let started = env.ws.update_in(env.cx, |w, window, cx| {
        w.main_view()
            .update(cx, |v, cx| v.edit_shown_reference(&ask, None, window, cx))
    });
    assert!(started, "the edit starts on a reference the panel shows");
    assert_eq!(env.editing().map(|(p, b, _)| (p, b)), Some((notes, ask)));
    assert_eq!(env.main_page(), ana, "the page did not change");
    let missing = BlockId::new();
    let started = env.ws.update_in(env.cx, |w, window, cx| {
        w.main_view().update(cx, |v, cx| {
            v.edit_shown_reference(&missing, None, window, cx)
        })
    });
    assert!(!started, "a block the panel does not show starts no edit");
}

#[gpui::test]
fn ac_le_12_typing_in_a_reference_does_not_requery_the_panel(cx: &mut TestAppContext) {
    let mut env = setup(cx, "[[Ana]]");
    env.open_ana();
    let ask = env.seeded.ask.clone();
    let ana = env.seeded.ana.clone();
    let started = env.ws.update_in(env.cx, |w, window, cx| {
        w.main_view()
            .update(cx, |v, cx| v.edit_shown_reference(&ask, None, window, cx))
    });
    assert!(started);
    env.type_text("a");
    env.idle_flush();
    let queries = |env: &mut Env| {
        env.ws
            .update(env.cx, |w, cx| w.main_view().read(cx).refs_queries())
    };
    let version = |env: &mut Env| env.app.read_with(env.cx, |a, _| a.refs_version);
    let (q0, v0) = (queries(&mut env), version(&mut env));

    env.type_text("bc");
    env.idle_flush();
    env.type_text("d");
    env.idle_flush();
    assert!(
        version(&mut env) >= v0 + 2,
        "two local flushes reached the index"
    );
    assert_eq!(
        queries(&mut env),
        q0,
        "a flush of the typed text does not re-query the 2,000-row panel (LE-11)"
    );
    assert_eq!(env.text(&ask), format!("{ASK}abcd"));
    assert_eq!(env.editing().map(|(_, b, _)| b), Some(ask.clone()));

    let other = BlockId::new();
    env.app.update(env.cx, |a, cx| {
        let page = a.store.create_page("Other notes").unwrap();
        a.store
            .execute(
                &page,
                vec![utopia_core::Command::InsertBlock {
                    id: other.clone(),
                    parent: None,
                    after: None,
                    text: "See [[Ana]] again".into(),
                    kind: utopia_core::BlockKind::Bullet,
                }],
                Default::default(),
            )
            .unwrap();
        a.changed(vec![page], true, cx);
    });
    env.idle_flush();
    assert!(
        queries(&mut env) > q0,
        "a change on another page still refreshes the panel (AC-3.1)"
    );
    assert!(env.shown().contains(&other), "the new reference is shown");
    assert_eq!(env.editing().map(|(_, b, _)| b), Some(ask.clone()));

    let q1 = queries(&mut env);
    env.type_text("e");
    env.idle_flush();
    assert_eq!(queries(&mut env), q1, "typing is quiet again");
    env.keys("escape");
    env.idle_flush();
    assert!(
        queries(&mut env) > q1,
        "the end of the edit refreshes the panel"
    );
    assert_eq!(env.main_page(), Some(ana));
}
