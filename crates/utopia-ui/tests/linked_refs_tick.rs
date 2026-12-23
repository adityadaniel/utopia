use chrono::NaiveDate;
use gpui::{
    px, size, AppContext as _, Bounds, Entity, Modifiers, Pixels, TestAppContext, VisualTestContext,
};
use utopia_core::{BlockId, BlockKind, Command, PageId};
use utopia_store::Store;
use utopia_ui::actions::install_keymap;
use utopia_ui::app_state::AppState;
use utopia_ui::page_view::RefContext;
use utopia_ui::theme::Theme;
use utopia_ui::workspace::Workspace;

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 2).unwrap()
}

struct Seeded {
    ana: PageId,
    notes: PageId,
    rent: BlockId,
    van: BlockId,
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
    store.sync_index().unwrap();
    Seeded {
        ana,
        notes,
        rent,
        van,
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

    fn checked(&mut self, block: &BlockId) -> bool {
        let notes = self.seeded.notes.clone();
        self.app.update(self.cx, |app, _| {
            app.store
                .page_state(&notes)
                .unwrap()
                .block(block)
                .unwrap()
                .checked
        })
    }

    fn drawn(&mut self, sel: String) -> Option<Bounds<Pixels>> {
        let sel: &'static str = Box::leak(sel.into_boxed_str());
        self.cx.debug_bounds(sel)
    }

    fn find(&mut self, pattern: impl Fn(usize) -> String) -> Bounds<Pixels> {
        self.cx.run_until_parked();
        (0..80)
            .find_map(|ix| self.drawn(pattern(ix)))
            .unwrap_or_else(|| panic!("{} was not rendered", pattern(0)))
    }

    fn click(&mut self, at: Bounds<Pixels>) {
        self.cx.simulate_click(at.center(), Modifiers::default());
        self.cx.run_until_parked();
    }

    fn main_page(&mut self) -> Option<PageId> {
        self.ws.update(self.cx, |w, cx| w.main_page(cx))
    }

    fn context(&mut self) -> RefContext {
        self.ws
            .update(self.cx, |w, cx| w.main_view().read(cx).reference_context())
    }

    fn scroll_main(&mut self, dy: f32) {
        let main = self.find(|_| "main-pane".to_string());
        self.cx.simulate_event(gpui::ScrollWheelEvent {
            position: main.center(),
            delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(dy))),
            ..Default::default()
        });
        self.cx.run_until_parked();
    }

    fn set_up_reference_context(&mut self) -> RefContext {
        let more = self.find(|ix| format!("hit-more-{ix}-1"));
        self.click(more);
        let filter = self.find(|_| "refs-filter-button-closed".to_string());
        self.click(filter);
        self.cx.simulate_input("a");
        self.cx.run_until_parked();
        let before = self.context();
        assert!(before.controls_open, "the filter controls are open");
        assert!(before.query.contains("Some(\"a\")"), "{before:?}");
        assert_eq!(before.expanded.len(), 1, "one \"+N more\" is open");
        assert!(
            before.scroll != (0, 0.),
            "the column is scrolled: {before:?}"
        );
        before
    }

    fn newest(&mut self, pattern: impl Fn(usize) -> String) -> Bounds<Pixels> {
        self.cx.run_until_parked();
        (0..80)
            .rev()
            .find_map(|ix| self.drawn(pattern(ix)))
            .unwrap_or_else(|| panic!("{} was not rendered", pattern(0)))
    }

    fn undo(&mut self) {
        self.cx.simulate_keystrokes("cmd-z");
        self.cx.run_until_parked();
    }
}

#[gpui::test]
fn ac_le_2_ticking_a_reference_to_do_writes_it_and_stays_on_the_page(cx: &mut TestAppContext) {
    let mut env = setup(cx, "[[Ana]]");
    env.open_ana();
    let ana = Some(env.seeded.ana.clone());
    let rent = env.seeded.rent.clone();
    assert!(!env.checked(&rent));
    let before = env.set_up_reference_context();
    let open = env.tasks_count();

    let boxed = env.newest(|ix| format!("hit-todo-{ix}"));
    env.click(boxed);
    assert_eq!(env.tasks_count(), open - 1, "the Tasks count went down");
    assert!(env.checked(&rent), "the tick wrote the source page's shard");
    assert_eq!(env.main_page(), ana, "the tick did not navigate");
    assert_eq!(
        env.context(),
        before,
        "the filters, the open controls, the open \"+N more\" and the scroll stay (LE-4)"
    );

    env.undo();
    assert!(!env.checked(&rent), "Cmd+Z clears the tick in one step");
    assert_eq!(env.main_page(), ana);
    assert_eq!(env.tasks_count(), open, "the Tasks count is back");
}

#[gpui::test]
fn ac_le_2_ticking_an_inline_child_to_do_writes_it(cx: &mut TestAppContext) {
    let mut env = setup(cx, "[[Ana]]");
    env.open_ana();
    let ana = Some(env.seeded.ana.clone());
    let van = env.seeded.van.clone();

    let boxed = env.find(|ix| format!("hit-child-todo-{ix}-0"));
    env.click(boxed);
    assert!(env.checked(&van), "the child's tick wrote its block");
    assert_eq!(env.main_page(), ana, "the tick did not navigate");

    env.undo();
    assert!(!env.checked(&van), "Cmd+Z clears it in one step");
}

#[gpui::test]
fn le_1_a_click_on_the_row_text_still_opens_the_source_page(cx: &mut TestAppContext) {
    let mut env = setup(cx, "[[Ana]]");
    env.open_ana();
    let text = env.find(|ix| format!("hit-child-text-{ix}-1"));
    env.click(text);
    assert_eq!(
        env.main_page(),
        Some(env.seeded.notes.clone()),
        "a click outside the box opens the page it came from"
    );
}

const DAY_LINK: &str = "[[November 2nd, 2026]]";

impl Env<'_> {
    fn in_feed(&mut self) -> bool {
        self.ws
            .update(self.cx, |w, cx| w.main_view().read(cx).is_journal())
    }
}

#[gpui::test]
fn ac_le_2_ticking_a_scheduled_to_do_in_the_feed_keeps_the_feed(cx: &mut TestAppContext) {
    let mut env = setup(cx, DAY_LINK);
    assert!(env.in_feed(), "the launch view is the Daily Notes feed");
    let (rent, van) = (env.seeded.rent.clone(), env.seeded.van.clone());
    let before = env.context();

    let boxed = env.find(|ix| format!("hit-todo-{ix}"));
    env.click(boxed);
    assert!(env.checked(&rent), "the tick wrote the source page's shard");
    assert!(env.in_feed(), "the tick did not leave the feed");
    assert_eq!(env.context(), before, "the feed's context stays (LE-4)");

    let child = env.find(|ix| format!("hit-child-todo-{ix}-0"));
    env.click(child);
    assert!(env.checked(&van), "an inline child ticks in the feed too");
    assert!(env.in_feed());

    env.undo();
    assert!(
        !env.checked(&van),
        "Cmd+Z clears the child's tick in one step"
    );
    assert!(env.checked(&rent), "and leaves the first tick");
    env.undo();
    assert!(!env.checked(&rent), "the next Cmd+Z clears the first tick");
    assert!(env.in_feed());
}

impl Env<'_> {
    fn tasks_count(&mut self) -> usize {
        self.cx.run_until_parked();
        self.ws.update(self.cx, |w, _| w.open_task_count())
    }
}

#[gpui::test]
fn ac_le_11_the_sidebar_checkbox_ticks_and_the_tasks_count_follows(cx: &mut TestAppContext) {
    let mut env = setup(cx, "[[Ana]]");
    env.open_ana();
    env.cx.simulate_keystrokes("escape cmd-shift-\\");
    env.cx.run_until_parked();
    let ana = Some(env.seeded.ana.clone());
    let rent = env.seeded.rent.clone();
    let open = env.tasks_count();
    let before = env.context();

    let boxed = env.find(|ix| format!("ref-block-todo-{ix}"));
    env.click(boxed);
    assert!(env.checked(&rent), "the sidebar's box ticked the block");
    assert_eq!(env.main_page(), ana, "the column did not change");
    assert_eq!(env.context(), before, "the column's context stays (LE-4)");
    assert_eq!(env.tasks_count(), open - 1, "the Tasks count went down");

    env.undo();
    assert!(!env.checked(&rent), "Cmd+Z clears it in one step");
    assert_eq!(env.tasks_count(), open, "the Tasks count is back");
}
