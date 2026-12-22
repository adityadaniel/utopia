use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use chrono::NaiveDate;
use utopia_core::{outline, PageId};
use utopia_store::{sha256_hex, Store};
use utopia_sync::relay::{Relay, RelayTransport};
use utopia_sync::{
    CursorSpace, Manifest, PullResponse, PushRequest, PushResponse, SyncEngine, SyncStatus,
    Transport,
};

struct CountingGets {
    inner: RelayTransport,
    gets: Arc<AtomicUsize>,
}

impl Transport for CountingGets {
    fn cursor_space(&self) -> CursorSpace {
        self.inner.cursor_space()
    }
    fn manifest(&mut self, if_none_match: Option<u64>) -> utopia_sync::Result<Option<Manifest>> {
        self.inner.manifest(if_none_match)
    }
    fn push(&mut self, page: &PageId, req: PushRequest) -> utopia_sync::Result<PushResponse> {
        self.inner.push(page, req)
    }
    fn pull(&mut self, page: &PageId, since_seq: u64) -> utopia_sync::Result<PullResponse> {
        self.inner.pull(page, since_seq)
    }
    fn put_snapshot(
        &mut self,
        page: &PageId,
        covers_seq: u64,
        payload: Vec<u8>,
    ) -> utopia_sync::Result<()> {
        self.inner.put_snapshot(page, covers_seq, payload)
    }
    fn get_blob(&mut self, hash: &str) -> utopia_sync::Result<Option<Vec<u8>>> {
        self.gets.fetch_add(1, Ordering::SeqCst);
        self.inner.get_blob(hash)
    }
}

#[test]
fn p0_9b_a_blob_that_fails_its_hash_check_is_reported_not_synced() {
    let relay = Relay::new();
    let hash = sha256_hex(b"the real attachment");
    RelayTransport::new(relay.clone(), "g1")
        .put_blob(&hash, b"something else".to_vec())
        .unwrap();

    let mut store = Store::open_in_memory().unwrap();
    store.set_today(Some(NaiveDate::from_ymd_opt(2026, 12, 22).unwrap()));
    let page = store.create_page("Attachment").unwrap();
    let plan = outline::append_block(store.page_state(&page).unwrap(), None);
    let block = store
        .execute_plan(&page, plan, None)
        .unwrap()
        .unwrap()
        .block;
    store
        .set_block_text(&page, &block, &format!("[a.txt](blob:{hash})"), None, None)
        .unwrap();
    store.commit_block(&page, &block).unwrap();
    assert_eq!(store.missing_blobs().unwrap(), vec![hash.clone()]);

    let gets = Arc::new(AtomicUsize::new(0));
    let mut t = CountingGets {
        inner: RelayTransport::new(relay.clone(), "g1"),
        gets: gets.clone(),
    };
    let mut engine = SyncEngine::new(&store).unwrap();
    let result = engine.sync_once(&mut store, &mut t);

    let report = result.as_ref().unwrap();
    assert!(
        report
            .failed
            .iter()
            .any(|f| format!("{:?}", f.kind).contains(&hash)),
        "the bad blob is in report.failed: {:?}",
        report.failed
    );
    assert_eq!(report.blobs_down, 0);
    assert!(
        !matches!(
            SyncStatus::from_result(&result, &store),
            SyncStatus::Synced { .. }
        ),
        "a round with a bad blob is not Synced"
    );
    assert_eq!(gets.load(Ordering::SeqCst), 1, "downloaded once per round");
    assert!(!store.has_blob(&hash), "the bad bytes are never stored");

    let log_dir = tempfile::tempdir().unwrap();
    let line = utopia_sync::log::SyncLog::new(log_dir.path(), "g", "test")
        .entry(&result, &store, None)
        .expect("a round with a failure is logged");
    assert!(line.to_string().contains(&hash), "{line}");
}
