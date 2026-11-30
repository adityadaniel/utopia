#![allow(dead_code)]

use std::path::Path;

use chrono::NaiveDate;
use gpui::{
    px, size, AppContext as _, Entity, Modifiers, Pixels, Size, TestAppContext, VisualTestContext,
};
use utopia_core::{BlockId, BlockKind, Command, PageId};
use utopia_store::{EditOpts, Store};
use utopia_ui::actions::install_keymap;
use utopia_ui::app_state::AppState;
use utopia_ui::settings::{SettingsView, Tab};
use utopia_ui::theme::Theme;
use utopia_ui::workspace::Workspace;

pub fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 2).unwrap()
}

pub fn keys(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

pub fn input(cx: &mut VisualTestContext, text: &str) {
    cx.simulate_input(text);
    cx.run_until_parked();
}

pub fn click(cx: &mut VisualTestContext, sel: &'static str) {
    let at = cx
        .debug_bounds(sel)
        .unwrap_or_else(|| panic!("{sel} was not rendered"));
    cx.simulate_click(at.center(), Modifiers::default());
    cx.run_until_parked();
}

pub fn open(ws: &Entity<Workspace>, page: &PageId, cx: &mut VisualTestContext) {
    let page = page.clone();
    ws.update_in(cx, |w, window, cx| {
        w.open(page, None, None, false, window, cx)
    });
    cx.run_until_parked();
}

pub fn open_date(
    ws: &Entity<Workspace>,
    day: NaiveDate,
    sidebar: bool,
    focus: bool,
    cx: &mut VisualTestContext,
) {
    ws.update_in(cx, |w, window, cx| {
        w.open_date(day, sidebar, focus, window, cx)
    });
    cx.run_until_parked();
}

pub fn window<R>(
    cx: &mut TestAppContext,
    vim: bool,
    window: Option<Size<Pixels>>,
    seed: impl FnOnce(&mut Store) -> R,
) -> (
    Entity<AppState>,
    Entity<Workspace>,
    &mut VisualTestContext,
    R,
) {
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
        if vim {
            utopia_ui::appearance::set_vim(cx, true, Path::new("")).unwrap();
        }
    });
    let mut store = Store::open_in_memory().unwrap();
    store.set_today(Some(today()));
    let seeded = seed(&mut store);
    let app = cx.new(|_| AppState::new(store));
    let app2 = app.clone();
    let (ws, cx) = cx.add_window_view(|window, cx| Workspace::new(app2, window, cx));
    if let Some(window) = window {
        cx.simulate_resize(window);
    }
    (app, ws, cx, seeded)
}

pub fn new_store() -> Store {
    let mut store = Store::open_in_memory().unwrap();
    store.set_today(Some(today()));
    store
}

pub fn show<'a>(
    cx: &'a mut TestAppContext,
    store: Store,
    appearance: Option<&Path>,
    window: Option<Size<Pixels>>,
) -> (
    Entity<AppState>,
    Entity<Workspace>,
    &'a mut VisualTestContext,
) {
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
        if let Some(dir) = appearance {
            utopia_ui::appearance::install(cx, dir);
        }
    });
    let app = cx.new(|_| AppState::new(store));
    let app2 = app.clone();
    let (ws, cx) = cx.add_window_view(|window, cx| Workspace::new(app2, window, cx));
    if let Some(window) = window {
        cx.simulate_resize(window);
    }
    (app, ws, cx)
}

pub fn launch(
    cx: &mut TestAppContext,
    vim: bool,
    size: Option<Size<Pixels>>,
    seed: impl FnOnce(&mut Store),
) -> (Entity<AppState>, Entity<Workspace>, &mut VisualTestContext) {
    let (app, ws, cx, ()) = window(cx, vim, size, seed);
    ws.update_in(cx, |w, window, cx| w.open_launch_page(window, cx));
    cx.run_until_parked();
    (app, ws, cx)
}

pub fn launch_page(
    cx: &mut TestAppContext,
    vim: bool,
    size: Option<Size<Pixels>>,
    seed: impl FnOnce(&mut Store) -> PageId,
) -> (
    Entity<AppState>,
    Entity<Workspace>,
    &mut VisualTestContext,
    PageId,
) {
    let (app, ws, cx, page) = window(cx, vim, size, seed);
    open(&ws, &page, cx);
    (app, ws, cx, page)
}

pub fn settings<'a>(
    cx: &'a mut TestAppContext,
    dir: &Path,
    tab: Tab,
    window: Option<(f32, f32)>,
) -> (Entity<SettingsView>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let path = dir.to_path_buf();
    let (view, cx) = cx.add_window_view(|window, cx| SettingsView::new(path, tab, window, cx));
    if let Some((w, h)) = window {
        cx.simulate_resize(size(px(w), px(h)));
        cx.run_until_parked();
    }
    (view, cx)
}

pub fn today_page(app: &Entity<AppState>, cx: &mut VisualTestContext) -> PageId {
    app.update(cx, |app, _| app.store.draft_daily(today()).unwrap())
}

pub fn rows(
    app: &Entity<AppState>,
    page: &PageId,
    cx: &mut VisualTestContext,
) -> Vec<(String, usize)> {
    app.update(cx, |app, _| {
        let st = app.store.page_state(page).unwrap();
        st.live_preorder()
            .into_iter()
            .map(|(id, d)| (st.block(&id).unwrap().text.clone(), d))
            .collect()
    })
}

pub fn live_blocks(
    app: &Entity<AppState>,
    page: &PageId,
    cx: &mut VisualTestContext,
) -> Vec<BlockId> {
    app.update(cx, |app, _| {
        app.store
            .page_state(page)
            .unwrap()
            .live_preorder()
            .into_iter()
            .map(|(id, _)| id)
            .collect()
    })
}

pub trait Seed {
    fn insert_block(
        &mut self,
        page: &PageId,
        id: BlockId,
        parent: Option<BlockId>,
        after: Option<BlockId>,
        text: String,
        kind: BlockKind,
    );
    fn insert_quiet(&mut self, page: &PageId, text: String, kind: BlockKind);
}

impl Seed for Store {
    fn insert_block(
        &mut self,
        page: &PageId,
        id: BlockId,
        parent: Option<BlockId>,
        after: Option<BlockId>,
        text: String,
        kind: BlockKind,
    ) {
        let insert = Command::InsertBlock {
            id,
            parent,
            after,
            text,
            kind,
        };
        self.execute(page, vec![insert], Default::default())
            .unwrap();
    }

    fn insert_quiet(&mut self, page: &PageId, text: String, kind: BlockKind) {
        let insert = Command::InsertBlock {
            id: BlockId::new(),
            parent: None,
            after: None,
            text,
            kind,
        };
        let opts = EditOpts {
            no_undo: true,
            ..Default::default()
        };
        self.execute(page, vec![insert], opts).unwrap();
    }
}
