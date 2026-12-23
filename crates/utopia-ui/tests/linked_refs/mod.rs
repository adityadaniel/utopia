#![allow(dead_code)]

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

pub const ASK: &str = "Ask [[Ana]] about relay quota";
pub const DAY_LINK: &str = "[[November 2nd, 2026]]";
pub const CALL: &str = "Call [[November 2nd, 2026]] back";

pub fn today() -> chrono::NaiveDate {
    chrono::NaiveDate::from_ymd_opt(2026, 11, 2).unwrap()
}

pub struct Seeded {
    pub ana: PageId,
    pub notes: PageId,
    pub ask: BlockId,
    pub pack: BlockId,
    pub call: Option<(PageId, BlockId)>,
}

pub fn insert(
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

pub fn seed(store: &mut Store, link: &str) -> Seeded {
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
    let call = (link == DAY_LINK).then(|| {
        let yesterday = today().pred_opt().unwrap();
        let day = store.ensure_daily_page(yesterday).unwrap();
        let call = insert(
            store,
            &day,
            None,
            None,
            "Call [[November 2nd, 2026]] back",
            BlockKind::Bullet,
        );
        (day, call)
    });
    store.sync_index().unwrap();
    Seeded {
        ana,
        notes,
        ask,
        pack,
        call,
    }
}

pub struct Env<'a> {
    pub app: Entity<AppState>,
    pub ws: Entity<Workspace>,
    pub cx: &'a mut VisualTestContext,
    pub seeded: Seeded,
}

pub fn setup<'a>(cx: &'a mut TestAppContext, link: &str) -> Env<'a> {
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
    pub fn open_ana(&mut self) {
        let ana = self.seeded.ana.clone();
        self.ws.update_in(self.cx, |w, window, cx| {
            w.open(ana, None, None, false, window, cx)
        });
        self.cx.simulate_keystrokes("escape");
        self.cx.run_until_parked();
        self.scroll_main(-600.);
    }

    pub fn drawn(&mut self, sel: String) -> Option<Bounds<Pixels>> {
        let sel: &'static str = Box::leak(sel.into_boxed_str());
        self.cx.debug_bounds(sel)
    }

    pub fn find(&mut self, pattern: impl Fn(usize) -> String) -> (usize, Bounds<Pixels>) {
        self.cx.run_until_parked();
        (0..120)
            .find_map(|ix| Some((ix, self.drawn(pattern(ix))?)))
            .unwrap_or_else(|| panic!("{} was not rendered", pattern(0)))
    }

    pub fn newest(&mut self, pattern: impl Fn(usize) -> String) -> (usize, Bounds<Pixels>) {
        self.cx.run_until_parked();
        (0..120)
            .rev()
            .find_map(|ix| Some((ix, self.drawn(pattern(ix))?)))
            .unwrap_or_else(|| panic!("{} was not rendered", pattern(0)))
    }

    pub fn click_at(&mut self, at: Point<Pixels>, modifiers: Modifiers) {
        self.cx.simulate_click(at, modifiers);
        self.cx.run_until_parked();
    }

    pub fn click(&mut self, at: Bounds<Pixels>) {
        self.click_at(at.center(), Modifiers::default());
    }

    pub fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    pub fn type_text(&mut self, text: &str) {
        self.cx.simulate_input(text);
        self.cx.run_until_parked();
    }

    pub fn main_page(&mut self) -> Option<PageId> {
        self.ws.update(self.cx, |w, cx| w.main_page(cx))
    }

    pub fn context(&mut self) -> RefContext {
        self.ws
            .update(self.cx, |w, cx| w.main_view().read(cx).reference_context())
    }

    pub fn frame_queries(&mut self) -> usize {
        self.ws.update(self.cx, |w, cx| {
            w.main_view().read(cx).ref_children_frame_queries()
        })
    }

    pub fn editing(&mut self) -> Option<(PageId, BlockId, usize)> {
        self.ws.update(self.cx, |w, cx| {
            let e = w.editor().read(cx);
            e.target()
                .map(|t| (t.page.clone(), t.block.clone(), e.cursor()))
        })
    }

    pub fn text(&mut self, block: &BlockId) -> String {
        let notes = self.seeded.notes.clone();
        self.text_on(&notes, block)
    }

    pub fn text_on(&mut self, page: &PageId, block: &BlockId) -> String {
        self.app.update(self.cx, |app, _| {
            app.store
                .page_state(page)
                .unwrap()
                .block(block)
                .unwrap()
                .text
                .clone()
        })
    }

    pub fn outline(&mut self) -> Vec<(BlockId, Option<BlockId>)> {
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

    pub fn scroll_main(&mut self, dy: f32) {
        let (_, main) = self.find(|_| "main-pane".to_string());
        self.cx.simulate_event(gpui::ScrollWheelEvent {
            position: main.center(),
            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(dy))),
            ..Default::default()
        });
        self.cx.run_until_parked();
    }

    pub fn set_up_reference_context(&mut self) -> RefContext {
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

    pub fn shown(&mut self) -> Vec<BlockId> {
        self.cx.run_until_parked();
        self.ws
            .update(self.cx, |w, cx| w.main_view().read(cx).shown_references())
    }

    pub fn idle_flush(&mut self) {
        self.cx
            .executor()
            .advance_clock(std::time::Duration::from_millis(1200));
        self.cx.run_until_parked();
    }

    pub fn undo(&mut self) {
        self.keys("cmd-z");
    }
}

pub fn end_of_line(b: Bounds<Pixels>) -> Point<Pixels> {
    point(b.right() - px(2.), b.center().y)
}
