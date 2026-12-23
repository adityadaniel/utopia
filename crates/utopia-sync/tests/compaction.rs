use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use chrono::NaiveDate;
use utopia_core::{outline, PageId};
use utopia_store::Store;
use utopia_sync::relay::{Relay, RelayTransport};
use utopia_sync::{
    exchange, CursorSpace, Manifest, PullResponse, PushRequest, PushResponse, SyncEngine,
    SyncError, Transport, SNAPSHOT_TAIL_UPDATES,
};

fn long_page(store: &mut Store) -> PageId {
    store.set_today(Some(NaiveDate::from_ymd_opt(2026, 12, 22).unwrap()));
    let page = store.create_page("Compacted").unwrap();
    let plan = outline::append_block(store.page_state(&page).unwrap(), None);
    let block = store
        .execute_plan(&page, plan, None)
        .unwrap()
        .unwrap()
        .block;
    for n in 0..=SNAPSHOT_TAIL_UPDATES {
        store
            .set_block_text(&page, &block, &format!("edit {n}"), None, None)
            .unwrap();
        store.commit_block(&page, &block).unwrap();
    }
    page
}

fn queue_snapshot<T: Transport>(engine: &mut SyncEngine, store: &mut Store, t: &mut T) {
    let out = engine.prepare(store).unwrap();
    let inc = exchange(t, out).unwrap();
    assert!(!inc.compact.is_empty(), "the relay asks for compaction");
    engine.apply(store, inc).unwrap();
}

#[test]
fn p0_9a_a_queued_snapshot_survives_a_failed_exchange() {
    let relay = Relay::new();
    let mut store = Store::open_in_memory().unwrap();
    let page = long_page(&mut store);
    let mut engine = SyncEngine::new(&store).unwrap();
    let mut t = RelayTransport::new(relay.clone(), "g1");
    queue_snapshot(&mut engine, &mut store, &mut t);
    let before = relay.log_len("g1", page.as_str());
    assert!(before as u64 > SNAPSHOT_TAIL_UPDATES, "{before} log rows");

    t.offline = true;
    assert!(engine.sync_once(&mut store, &mut t).is_err());
    t.offline = false;
    let report = engine.sync_once(&mut store, &mut t).unwrap();

    assert_eq!(report.snapshots, 1, "the queued snapshot was sent");
    assert_eq!(
        relay.log_len("g1", page.as_str()),
        0,
        "the relay log was compacted"
    );
}

struct Refusing {
    inner: RelayTransport,
    puts: Arc<AtomicUsize>,
}

impl Transport for Refusing {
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
    fn put_snapshot(&mut self, _: &PageId, _: u64, _: Vec<u8>) -> utopia_sync::Result<()> {
        self.puts.fetch_add(1, Ordering::SeqCst);
        Err(SyncError::Refused {
            status: 413,
            message: "quota exceeded".into(),
        })
    }
}

#[test]
fn p0_9a_a_refused_snapshot_is_reported_and_not_sent_again_for_the_same_head() {
    let relay = Relay::new();
    let mut store = Store::open_in_memory().unwrap();
    let page = long_page(&mut store);
    let mut engine = SyncEngine::new(&store).unwrap();
    let puts = Arc::new(AtomicUsize::new(0));
    let mut t = Refusing {
        inner: RelayTransport::new(relay.clone(), "g1"),
        puts: puts.clone(),
    };

    let report = engine.sync_once(&mut store, &mut t).unwrap();
    assert_eq!(report.snapshots, 0, "no snapshot is claimed as sent");
    assert!(
        report.failed.iter().any(|f| f.page.as_ref() == Some(&page)),
        "the refused page is named: {:?}",
        report.failed
    );
    assert_eq!(puts.load(Ordering::SeqCst), 1);

    let again = engine.sync_once(&mut store, &mut t).unwrap();
    assert_eq!(
        puts.load(Ordering::SeqCst),
        1,
        "the same head was sent again"
    );
    assert!(again.failed.is_empty(), "{:?}", again.failed);
    let out = engine.prepare(&mut store).unwrap();
    assert!(
        out.snapshots.is_empty(),
        "the refused snapshot stays queued"
    );
    assert!(relay.log_len("g1", page.as_str()) as u64 > SNAPSHOT_TAIL_UPDATES);
}
