use std::sync::Arc;

use utopia_ffi::{Graph, OutlineLine, SyncOutcome};
use utopia_sync::{http::HttpTransport, Transport};

const SECRET: &str = "shared secret";

struct Relay {
    url: String,
    _runtime: tokio::runtime::Runtime,
}

impl Relay {
    fn start() -> Self {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let db = Arc::new(utopia_syncd::Db::open_in_memory().unwrap());
        let app = utopia_syncd::router(db, utopia_syncd::Config::default());
        let listener = runtime
            .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
            .unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        runtime.spawn(async move { utopia_syncd::serve(listener, app).await.unwrap() });
        Self {
            url,
            _runtime: runtime,
        }
    }
}

fn device() -> Arc<Graph> {
    let g = Graph::in_memory().unwrap();
    g.set_today(Some("2026-11-02".into())).unwrap();
    g
}

fn capture(g: &Graph, text: &str) {
    g.append_outline(vec![OutlineLine {
        text: text.into(),
        depth: 0,
        todo: false,
    }])
    .unwrap();
}

fn sync(g: &Graph, relay: &Relay, pass: Option<&str>) -> SyncOutcome {
    sync_as(g, relay, "g1", pass)
}

fn sync_as(g: &Graph, relay: &Relay, graph_id: &str, pass: Option<&str>) -> SyncOutcome {
    g.sync(
        relay.url.clone(),
        graph_id.into(),
        None,
        pass.map(str::to_string),
    )
    .unwrap()
}

fn pushed(outcome: SyncOutcome) -> u32 {
    match outcome {
        SyncOutcome::Synced { summary } => summary.pushed,
        other => panic!("expected a clean round, got {other:?}"),
    }
}

fn refusal(outcome: SyncOutcome) -> String {
    match outcome {
        SyncOutcome::LocalError { message } => message,
        other => panic!("expected the round to be refused on this device, got {other:?}"),
    }
}

fn today_texts(g: &Graph) -> Vec<String> {
    g.today()
        .unwrap()
        .blocks
        .into_iter()
        .map(|b| b.text)
        .collect()
}

#[test]
fn p0_1_a_wrong_passphrase_pushes_nothing_and_keeps_its_edits() {
    let relay = Relay::start();
    let phone = device();
    capture(&phone, "written on the phone");
    assert!(pushed(sync(&phone, &relay, Some(SECRET))) > 0);

    let stranger = device();
    capture(&stranger, "written under the wrong key");
    let mut remote = HttpTransport::new(&relay.url, "g1", None).unwrap();
    let before = remote.manifest(None).unwrap().unwrap();
    for pass in [Some("wrong"), None] {
        let message = refusal(sync(&stranger, &relay, pass));
        assert!(
            message.contains("cannot be read") && message.contains("passphrase"),
            "{message}"
        );
        assert_eq!(remote.manifest(None).unwrap().unwrap(), before);
    }

    let laptop = device();
    pushed(sync(&laptop, &relay, Some(SECRET)));
    assert_eq!(today_texts(&laptop), vec!["written on the phone"]);

    assert!(
        pushed(sync(&stranger, &relay, Some(SECRET))) > 0,
        "the refused round kept the stranger's edit queued"
    );
    pushed(sync(&laptop, &relay, Some(SECRET)));
    for device in [&laptop, &stranger] {
        let mut lines = today_texts(device);
        lines.sort();
        assert_eq!(
            lines,
            ["written on the phone", "written under the wrong key"]
        );
    }
}

#[test]
fn p0_1_plaintext_against_an_encrypted_relay_pushes_nothing() {
    let relay = Relay::start();
    let phone = device();
    capture(&phone, "sealed");
    pushed(sync(&phone, &relay, Some(SECRET)));

    let plain = device();
    capture(&plain, "plaintext that must not reach the relay");
    refusal(sync(&plain, &relay, None));

    let laptop = device();
    pushed(sync(&laptop, &relay, Some(SECRET)));
    assert_eq!(today_texts(&laptop), vec!["sealed"]);
}

#[test]
fn p0_1_a_proven_key_is_frozen_into_the_graph() {
    let relay = Relay::start();
    let phone = device();
    capture(&phone, "first");
    pushed(sync(&phone, &relay, Some(SECRET)));
    pushed(sync(&phone, &relay, Some(SECRET)));

    for other in [Some("another passphrase"), None] {
        let message = refusal(sync(&phone, &relay, other));
        assert!(
            message.contains("original passphrase"),
            "{other:?}: {message}"
        );
    }
    pushed(sync(&phone, &relay, Some(SECRET)));
}

#[test]
fn p0_1_switching_relay_sends_the_whole_graph_to_the_new_one() {
    let first = Relay::start();
    let second = Relay::start();
    let phone = device();
    capture(&phone, "already on the first relay");
    pushed(sync(&phone, &first, None));
    pushed(sync(&phone, &first, None));

    pushed(sync(&phone, &second, None));
    let laptop = device();
    pushed(sync(&laptop, &second, None));
    assert_eq!(today_texts(&laptop), vec!["already on the first relay"]);
}

#[test]
fn p0_1_an_encrypted_graph_keeps_its_graph_id_and_says_so() {
    let relay = Relay::start();
    let phone = device();
    capture(&phone, "sealed under g1");
    pushed(sync(&phone, &relay, Some(SECRET)));
    pushed(sync(&phone, &relay, Some(SECRET)));

    let message = refusal(sync_as(&phone, &relay, "g2", Some(SECRET)));
    assert!(message.contains("already syncs as \"g1\""), "{message}");
    pushed(sync(&phone, &relay, Some(SECRET)));
}

#[test]
fn p0_1_a_plaintext_graph_may_move_to_another_graph_id() {
    let relay = Relay::start();
    let phone = device();
    capture(&phone, "not encrypted");
    pushed(sync(&phone, &relay, None));
    pushed(sync(&phone, &relay, None));

    pushed(sync_as(&phone, &relay, "g2", None));
    let laptop = device();
    pushed(sync_as(&laptop, &relay, "g2", None));
    assert_eq!(today_texts(&laptop), vec!["not encrypted"]);
}

#[test]
fn io_10_a_phone_with_no_token_and_no_passphrase_syncs_with_a_plaintext_relay() {
    let relay = Relay::start();
    let phone = device();
    capture(&phone, "plain note from the phone");
    assert!(pushed(sync(&phone, &relay, None)) > 0);

    let mac = device();
    pushed(sync(&mac, &relay, None));
    assert_eq!(today_texts(&mac), vec!["plain note from the phone"]);
}
