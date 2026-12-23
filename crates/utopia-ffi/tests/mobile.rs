//! The mobile surface (§14.3): daily capture, references, backlinks, offline + sync.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use utopia_ffi::{FfiError, Graph, OutlineLine, SyncOutcome, SyncSummary};

/// One draft line: the phone's whole write (ios-prd §4.2).
fn line(text: &str, depth: u32, todo: bool) -> OutlineLine {
    OutlineLine {
        text: text.into(),
        depth,
        todo,
    }
}

/// The counts of a clean round; every other answer is the test's failure.
fn synced(outcome: SyncOutcome) -> SyncSummary {
    match outcome {
        SyncOutcome::Synced { summary } => summary,
        other => panic!("expected a clean round, got {other:?}"),
    }
}

#[test]
fn capture_links_and_backlinks() {
    let dir = tempfile::tempdir().unwrap();
    let g = Graph::open(dir.path().join("m.utopia").to_string_lossy().into(), None).unwrap();
    g.set_today(Some("2026-11-02".into())).unwrap();
    let today = g.today().unwrap();
    assert_eq!(today.title, "November 2nd, 2026");
    assert_eq!(today.date.as_deref(), Some("2026-11-02"));
    // A visit makes no page (FR-1.2, AC-1.3); the first Send writes the day and its blocks.
    assert_eq!(today.blocks.len(), 0, "a visit writes nothing");
    let page = g
        .append_outline(vec![line("Call [[Dana]] about #taxes", 0, false)])
        .unwrap();
    let b1 = page.blocks[0].clone();
    assert_eq!(b1.plain, "Call Dana about #taxes");
    g.append_outline(vec![line("Lunch with [[Dana]]", 0, false)])
        .unwrap();
    let today = g.today().unwrap();
    assert_eq!(today.blocks.len(), 2);
    let dana = g
        .find_page("dana".into())
        .unwrap()
        .expect("page created on commit");
    let refs = g.backlinks(dana.id.clone()).unwrap();
    assert_eq!(refs.len(), 2);
    assert!(refs.iter().all(|r| r.page_title == "November 2nd, 2026"));
    assert_eq!(g.search_titles("da".into(), 5).unwrap(), vec!["Dana"]);
    // Edits re-index references.
    g.set_block_text(b1.id.clone(), "Call the accountant".into())
        .unwrap();
    assert_eq!(g.backlinks(dana.id.clone()).unwrap().len(), 1);
    assert!(matches!(
        g.set_block_text("nope".into(), "x".into()),
        Err(FfiError::NotFound { .. })
    ));
    assert!(g.find_page("Nobody".into()).unwrap().is_none());
}

#[test]
fn phone_and_desktop_sync_through_a_relay() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let db = Arc::new(utopia_syncd::Db::open_in_memory().unwrap());
    let app = utopia_syncd::router(db, utopia_syncd::Config::default());
    let listener = rt
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
        .unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    rt.spawn(async move { axum_serve(listener, app).await });
    let phone = Graph::in_memory().unwrap();
    let laptop = Graph::in_memory().unwrap();
    for g in [&phone, &laptop] {
        g.set_today(Some("2026-11-02".into())).unwrap();
    }
    let sync = |g: &Graph| {
        synced(
            g.sync(url.clone(), "g1".into(), None, Some("shared secret".into()))
                .unwrap(),
        )
    };
    // Offline capture on the phone, then sync.
    phone
        .append_outline(vec![line("idea on the train [[Atlas]]", 0, false)])
        .unwrap();
    assert!(sync(&phone).pushed > 0);
    sync(&laptop);
    let on_laptop = laptop.today().unwrap();
    assert!(on_laptop
        .blocks
        .iter()
        .any(|b| b.text == "idea on the train [[Atlas]]"));
    let atlas = laptop.find_page("Atlas".into()).unwrap().unwrap();
    assert_eq!(laptop.backlinks(atlas.id).unwrap().len(), 1);
    // And back.
    laptop
        .append_block(on_laptop.id.clone(), "reply from the desk".into())
        .unwrap();
    sync(&laptop);
    sync(&phone);
    let texts: Vec<String> = phone
        .today()
        .unwrap()
        .blocks
        .into_iter()
        .map(|b| b.text)
        .collect();
    assert!(
        texts.contains(&"reply from the desk".to_string()),
        "{texts:?}"
    );
    // Wrong E2E passphrase is refused on this device before anything is pushed.
    let stranger = Graph::in_memory().unwrap();
    let e = stranger
        .sync(url.clone(), "g1".into(), None, Some("wrong".into()))
        .unwrap();
    assert!(matches!(e, SyncOutcome::LocalError { .. }), "{e:?}");
}

async fn axum_serve(listener: tokio::net::TcpListener, app: utopia_syncd::Router) {
    utopia_syncd::serve(listener, app).await.unwrap();
}

/// A relay that accepts the connection, reads the request, waits `delay`, then answers 503
/// and closes. It exists to put a round on the wire for longer than a UI frame.
fn slow_relay(delay: Duration) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let s2 = stop.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            if s2.load(Ordering::SeqCst) {
                break;
            }
            let Ok(mut stream) = stream else { break };
            std::thread::spawn(move || {
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                std::thread::sleep(delay);
                let _ = stream
                    .write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n");
                let _ = stream.flush();
            });
        }
    });
    // The listener is owned by the thread, which serves until the process ends.
    format!("http://{addr}")
}

/// §14.3: sync must not freeze the rest of the mobile surface. Reading today's page and
/// capturing a block keep working while a round is on the wire (docs/state-machines/
/// ffi-mobile-sync.md, issue 1).
#[test]
fn ac_14_3_a_slow_relay_does_not_block_other_calls() {
    let url = slow_relay(Duration::from_millis(1500));
    let g = Arc::new(Graph::in_memory().unwrap());
    let g2 = g.clone();
    let round = std::thread::spawn(move || g2.sync(url, "g1".into(), None, None));
    std::thread::sleep(Duration::from_millis(300));
    let started = Instant::now();
    let _ = g.today().unwrap();
    g.append_outline(vec![line("captured while syncing", 0, false)])
        .unwrap();
    let waited = started.elapsed();
    assert!(
        waited < Duration::from_secs(1),
        "today() + append_block() waited {waited:?} for a round on the wire"
    );
    // The round itself still ends (the relay answered 503): the answer is Offline.
    let outcome = round.join().unwrap().unwrap();
    assert!(
        matches!(outcome, SyncOutcome::Offline { .. }),
        "{outcome:?}"
    );
}

/// §12.6: a second tap while a round is running starts nothing; it answers at once instead
/// of queueing a second full round behind the first (issue 2).
#[test]
fn ac_12_6_a_second_tap_during_a_round_is_busy() {
    let url = slow_relay(Duration::from_millis(1500));
    let g = Arc::new(Graph::in_memory().unwrap());
    let g2 = g.clone();
    let first_url = url.clone();
    let round = std::thread::spawn(move || g2.sync(first_url, "g1".into(), None, None));
    std::thread::sleep(Duration::from_millis(300));
    let started = Instant::now();
    let second = g.sync(url, "g1".into(), None, None).unwrap();
    let waited = started.elapsed();
    assert_eq!(
        second,
        SyncOutcome::Busy,
        "a tap during a round must not queue another one"
    );
    assert!(
        waited < Duration::from_secs(1),
        "the second tap waited {waited:?} behind the first round"
    );
    let outcome = round.join().unwrap().unwrap();
    assert!(
        matches!(outcome, SyncOutcome::Offline { .. }),
        "{outcome:?}"
    );
}

/// A relay that answers every request with a manifest for another protocol version
/// (§12.6): the client must refuse to push and say so.
fn incompatible_relay() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut stream = stream;
            let mut buf = [0u8; 4096];
            let _ = stream.read(&mut buf);
            let body = r#"{"rev":1,"protocol_version":99,"pages":[],"instance":"future"}"#;
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
        }
    });
    format!("http://{addr}")
}

/// §12.6: the three answers that used to arrive as one "Offline" are distinguishable, so
/// the shell can prompt for a re-auth or an update instead of blaming the network
/// (docs/state-machines/ffi-mobile-sync.md, issue 3).
#[test]
fn ac_12_6_a_refusal_is_not_offline() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let db = Arc::new(utopia_syncd::Db::open_in_memory().unwrap());
    let app = utopia_syncd::router(
        db,
        utopia_syncd::Config {
            tokens: vec!["right-token".into()],
            ..Default::default()
        },
    );
    let listener = rt
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
        .unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    rt.spawn(async move { axum_serve(listener, app).await });

    let g = Graph::in_memory().unwrap();
    assert_eq!(
        g.sync(url, "g1".into(), Some("wrong-token".into()), None)
            .unwrap(),
        SyncOutcome::NeedsAuth,
        "§12.6: 401 halts sync for a re-auth"
    );
    assert!(
        matches!(
            g.sync("http://127.0.0.1:1".into(), "g1".into(), None, None)
                .unwrap(),
            SyncOutcome::Offline { .. }
        ),
        "an unreachable relay is Offline"
    );
    assert_eq!(
        g.sync(incompatible_relay(), "g1".into(), None, None)
            .unwrap(),
        SyncOutcome::Unsupported { version: 99 },
        "§12.6: another protocol version is its own answer"
    );
}

#[test]
fn ac_3_7_a_draft_line_goes_past_twelve_levels() {
    let dir = tempfile::tempdir().unwrap();
    let g = Graph::open(dir.path().join("m.utopia").to_string_lossy().into(), None).unwrap();
    g.set_today(Some("2026-11-02".into())).unwrap();
    let lines: Vec<OutlineLine> = (0..15u32)
        .map(|d| line(&format!("level {d}"), d, false))
        .collect();
    let page = g
        .append_outline(lines)
        .expect("PRD 6.1: depth has no limit");
    let depths: Vec<u32> = page.blocks.iter().map(|b| b.depth).collect();
    assert_eq!(depths, (0..15u32).collect::<Vec<_>>());

    let deepest = page.blocks.last().unwrap().id.clone();
    let page = g
        .append_children(deepest, vec![line("child", 0, false)])
        .expect("an opened block at depth 14 takes children");
    assert_eq!(page.blocks.last().map(|b| b.depth), Some(15));
}
