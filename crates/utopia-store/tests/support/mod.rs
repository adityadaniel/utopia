#![allow(dead_code)]

use chrono::NaiveDate;
use utopia_core::outline::{self, Plan};
use utopia_core::{BlockId, PageId};
use utopia_store::Store;

pub fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

pub fn today() -> NaiveDate {
    date(2026, 11, 2)
}

pub struct TestStore {
    store: Store,
    _dir: tempfile::TempDir,
}

impl std::ops::Deref for TestStore {
    type Target = Store;
    fn deref(&self) -> &Store {
        &self.store
    }
}

impl std::ops::DerefMut for TestStore {
    fn deref_mut(&mut self) -> &mut Store {
        &mut self.store
    }
}

pub fn file_store() -> TestStore {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path().join("graph.utopia")).unwrap();
    store.set_today(Some(today()));
    TestStore { store, _dir: dir }
}

pub fn store_in_dir() -> (Store, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::open(dir.path().join("g.utopia")).unwrap();
    s.set_today(Some(today()));
    (s, dir)
}

pub fn run(s: &mut Store, page: &PageId, plan: Plan) -> Option<BlockId> {
    s.execute_plan(page, plan, None).unwrap().map(|f| f.block)
}

pub fn write_under(s: &mut Store, page: &PageId, parent: Option<&BlockId>, text: &str) -> BlockId {
    let plan = outline::append_block(s.page_state(page).unwrap(), parent);
    let id = run(s, page, plan).unwrap();
    s.set_block_text(page, &id, text, None, None).unwrap();
    s.commit_block(page, &id).unwrap();
    id
}

pub fn write(s: &mut Store, page: &PageId, text: &str) -> BlockId {
    write_under(s, page, None, text)
}

pub fn text(s: &mut Store, page: &PageId, block: &BlockId) -> String {
    s.page_state(page)
        .unwrap()
        .block(block)
        .unwrap()
        .text
        .clone()
}

pub fn rows(s: &mut Store, page: &PageId) -> Vec<(String, usize)> {
    let st = s.page_state(page).unwrap();
    st.live_preorder()
        .into_iter()
        .map(|(id, d)| (st.block(&id).unwrap().text.clone(), d))
        .collect()
}
