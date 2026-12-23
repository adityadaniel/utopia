use gpui::{
    point, px, size, AppContext as _, Bounds, Entity, Modifiers, Pixels, Point, TestAppContext,
    VisualTestContext,
};
use utopia_core::{BlockId, BlockKind, Command, PageId};
use utopia_store::Store;
use utopia_ui::actions::install_keymap;
use utopia_ui::app_state::AppState;
use utopia_ui::page_view::RefContext;
use utopia_ui::theme::Theme;
use utopia_ui::workspace::Workspace;

const ASK: &str = "Ask [[Ana]] about relay quota";

fn today() -> chrono::NaiveDate {
    chrono::NaiveDate::from_ymd_opt(2026, 11, 2).unwrap()
}

struct Seeded {
    ana: PageId,
    notes: PageId,
    ask: BlockId,
    pack: BlockId,
}

fn insert(
    store: &mut Store,
    page: &PageId,
    parent: Option<&BlockId>,
    after: Option<&BlockId>,
    text: &str,
    kind: BlockKind,
) -> BlockId {
    let id = BlockId::new();
    store
        .execute(
            page,
            vec![Command::InsertBlock {
                id: id.clone(),
                parent: parent.cloned(),
                after: after.cloned(),
                text: String::new(),
                kind,
            }],
            Default::default(),
        )
        .unwrap();
    store.set_block_text(page, &id, text, None, None).unwrap();
    store.commit_block(page, &id).unwrap();
    id
}

fn seed(store: &mut Store, link: &str) -> Seeded {
    let ana = store.create_page("Ana").unwrap();
    let mut last = None;
    for i in 0..30 {
        let line = format!("Line {i} about Ana");
        last = Some(insert(
            store,
            &ana,
            None,
            last.as_ref(),
            &line,
            BlockKind::Bullet,
        ));
    }
    let notes = store.create_page("Notes").unwrap();
    let rent = insert(
        store,
        &notes,
        None,
        None,
        &format!("Pay rent {link}"),
        BlockKind::Todo,
    );
    let plan = insert(
        store,
        &notes,
        None,
        Some(&rent),
        &format!("Plan the move with {link}"),
        BlockKind::Bullet,
    );
    let van = insert(
        store,
        &notes,
        Some(&plan),
        None,
        "Book the van",
        BlockKind::Todo,
    );
    let pack = insert(
        store,
        &notes,
        Some(&plan),
        Some(&van),
        "Pack",
        BlockKind::Bullet,
    );
    insert(
        store,
        &notes,
        Some(&plan),
        Some(&pack),
        "Label the boxes",
        BlockKind::Bullet,
    );
    let relay = insert(store, &notes, None, Some(&plan), "Relay", BlockKind::Bullet);
    let ask = insert(
        store,
        &notes,
        Some(&relay),
        None,
        &ASK.replace("[[Ana]]", link),
        BlockKind::Bullet,
    );
    store.sync_index().unwrap();
    Seeded {
        ana,
        notes,
        ask,
        pack,
    }
}

struct Env<'a> {
    app: Entity<AppState>,
    ws: Entity<Workspace>,
    cx: &'a mut VisualTestContext,
    seeded: Seeded,
}

fn setup<'a>(cx: &'a mut TestAppContext, link: &str) -> Env<'a> {
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let mut store = Store::open_in_memory().unwrap();
    store.set_today(Some(today()));
    let seeded = seed(&mut store, link);
    let app = cx.new(|_| AppState::new(store));
    let app2 = app.clone();
    let (ws, cx) = cx.add_window_view(|window, cx| Workspace::new(app2, window, cx));
    cx.simulate_resize(size(px(1280.), px(900.)));
    ws.update_in(cx, |w, window, cx| w.open_launch_page(window, cx));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    Env {
        app,
        ws,
        cx,
        seeded,
    }
}

impl Env<'_> {
    fn open_ana(&mut self) {
        let ana = self.seeded.ana.clone();
        self.ws.update_in(self.cx, |w, window, cx| {
            w.open(ana, None, None, false, window, cx)
        });
        self.cx.simulate_keystrokes("escape");
        self.cx.run_until_parked();
        self.scroll_main(-600.);
    }

    fn drawn(&mut self, sel: String) -> Option<Bounds<Pixels>> {
        let sel: &'static str = Box::leak(sel.into_boxed_str());
        self.cx.debug_bounds(sel)
    }

    fn find(&mut self, pattern: impl Fn(usize) -> String) -> (usize, Bounds<Pixels>) {
        self.cx.run_until_parked();
        (0..120)
            .find_map(|ix| Some((ix, self.drawn(pattern(ix))?)))
            .unwrap_or_else(|| panic!("{} was not rendered", pattern(0)))
    }

    fn newest(&mut self, pattern: impl Fn(usize) -> String) -> (usize, Bounds<Pixels>) {
        self.cx.run_until_parked();
        (0..120)
            .rev()
            .find_map(|ix| Some((ix, self.drawn(pattern(ix))?)))
            .unwrap_or_else(|| panic!("{} was not rendered", pattern(0)))
    }

    fn click_at(&mut self, at: Point<Pixels>, modifiers: Modifiers) {
        self.cx.simulate_click(at, modifiers);
        self.cx.run_until_parked();
    }

    fn click(&mut self, at: Bounds<Pixels>) {
        self.click_at(at.center(), Modifiers::default());
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    fn type_text(&mut self, text: &str) {
        self.cx.simulate_input(text);
        self.cx.run_until_parked();
    }

    fn main_page(&mut self) -> Option<PageId> {
        self.ws.update(self.cx, |w, cx| w.main_page(cx))
    }

    fn context(&mut self) -> RefContext {
        self.ws
            .update(self.cx, |w, cx| w.main_view().read(cx).reference_context())
    }

    fn frame_queries(&mut self) -> usize {
        self.ws.update(self.cx, |w, cx| {
            w.main_view().read(cx).ref_children_frame_queries()
        })
    }

    fn editing(&mut self) -> Option<(PageId, BlockId, usize)> {
        self.ws.update(self.cx, |w, cx| {
            let e = w.editor().read(cx);
            e.target()
                .map(|t| (t.page.clone(), t.block.clone(), e.cursor()))
        })
    }

    fn text(&mut self, block: &BlockId) -> String {
        let notes = self.seeded.notes.clone();
        self.app.update(self.cx, |app, _| {
            app.store
                .page_state(&notes)
                .unwrap()
                .block(block)
                .unwrap()
                .text
                .clone()
        })
    }

    fn outline(&mut self) -> Vec<(BlockId, Option<BlockId>)> {
        let notes = self.seeded.notes.clone();
        self.app.update(self.cx, |app, _| {
            let st = app.store.page_state(&notes).unwrap();
            st.live_preorder()
                .into_iter()
                .map(|(id, _)| {
                    let parent = st.parent_of(&id);
                    (id, parent)
                })
                .collect()
        })
    }

    fn scroll_main(&mut self, dy: f32) {
        let (_, main) = self.find(|_| "main-pane".to_string());
        self.cx.simulate_event(gpui::ScrollWheelEvent {
            position: main.center(),
            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(dy))),
            ..Default::default()
        });
        self.cx.run_until_parked();
    }

    fn set_up_reference_context(&mut self) -> RefContext {
        let (_, more) = self.find(|ix| format!("hit-more-{ix}-1"));
        self.click(more);
        let (_, filter) = self.find(|_| "refs-filter-button-closed".to_string());
        self.click(filter);
        self.type_text("a");
        self.scroll_main(-600.);
        self.scroll_main(-600.);
        let before = self.context();
        assert!(before.controls_open, "the filter controls are open");
        assert_eq!(before.expanded.len(), 1, "one \"+N more\" is open");
        assert!(
            before.scroll != (0, 0.),
            "the column is scrolled: {before:?}"
        );
        before
    }

    fn shown(&mut self) -> Vec<BlockId> {
        self.cx.run_until_parked();
        self.ws
            .update(self.cx, |w, cx| w.main_view().read(cx).shown_references())
    }

    fn idle_flush(&mut self) {
        self.cx
            .executor()
            .advance_clock(std::time::Duration::from_millis(1200));
        self.cx.run_until_parked();
    }

    fn undo(&mut self) {
        self.keys("cmd-z");
    }
}

fn end_of_line(b: Bounds<Pixels>) -> Point<Pixels> {
    point(b.right() - px(2.), b.center().y)
}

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
    env.keys("enter tab shift-tab");
    assert_eq!(
        env.outline(),
        outline,
        "Enter and Tab write no structure in a reference yet"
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
