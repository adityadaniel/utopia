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

#[test]
fn io_9_editor_round_trip_through_encrypted_relay() {
    let relay = Relay::start();
    let dir = tempfile::tempdir().unwrap();
    let open = |name: &str| {
        Graph::open(dir.path().join(name).to_string_lossy().into_owned(), None).unwrap()
    };
    let a = open("a.utopia");
    let b = open("b.utopia");
    let make = |text: &str, depth| utopia_ffi::EditorLine {
        id: utopia_core::BlockId::new().0,
        text: text.into(),
        depth,
        kind: "bullet".into(),
        level: 0,
        checked: false,
        collapsed: false,
        deadline: None,
    };
    let mut task = make("Write [[Draft]] [[Dec 23rd, 2026]]", 0);
    task.kind = "todo".into();
    task.deadline = Some("2026-12-28".into());
    let child = make("First", 1);
    let photo = dir.path().join("capture.txt");
    std::fs::write(&photo, b"example attachment").unwrap();
    let file = make(
        &a.editor_attachment(photo.to_string_lossy().into_owned())
            .unwrap(),
        0,
    );
    let lines = vec![task.clone(), child.clone(), file.clone()];
    let day = utopia_ffi::EditorTarget::Day {
        date: "2026-12-25".into(),
    };
    let id = a
        .editor_apply(day.clone(), vec![], lines.clone(), true, None)
        .unwrap();
    a.editor_apply(day, vec![], lines.clone(), true, None)
        .unwrap();
    assert!(pushed(sync(&a, &relay, Some(SECRET))) > 0);
    pushed(sync(&b, &relay, Some(SECRET)));
    let read = |g: &Graph| {
        g.editor_pages()
            .unwrap()
            .into_iter()
            .find(|p| p.id == id)
            .unwrap()
            .rows
    };
    let rows = read(&b);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].days.len(), 1);
    assert_eq!(rows[0].days[0].link, "Dec 23rd, 2026");
    assert_eq!(rows[0].days[0].date, "2026-12-23");
    assert_eq!(rows[0].line.deadline, task.deadline);
    assert_eq!(rows[1].line.depth, 1);
    assert_eq!(
        std::fs::read(rows[2].attachment_path.as_ref().unwrap()).unwrap(),
        b"example attachment"
    );
    let pages = b.editor_pages().unwrap();
    let day = pages.iter().find(|p| p.id == id).unwrap();
    assert_eq!(day.links, ["Draft", "Dec 23rd, 2026"]);
    assert!(b.find_page("Draft".into()).unwrap().is_some());
    task.checked = true;
    task.deadline = None;
    let mut moved = child.clone();
    moved.depth = 0;
    moved.text = "Revised".into();
    let next = vec![moved, task];
    let write = |old: Vec<_>, new: Vec<_>| {
        b.editor_apply(
            utopia_ffi::EditorTarget::Page { id: id.clone() },
            old,
            new,
            false,
            None,
        )
        .unwrap()
    };
    write(lines.clone(), next.clone());
    pushed(sync(&b, &relay, Some(SECRET)));
    pushed(sync(&a, &relay, Some(SECRET)));
    let rows = read(&a);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].line.text, "Revised");
    assert!(rows[1].line.checked);
    assert!(rows[1].line.deadline.is_none());
    write(next, lines);
    assert_eq!(read(&b)[2].line.id, file.id);
    drop(b);
    assert_eq!(read(&open("b.utopia"))[1].line.id, child.id);
}

fn editor_line(text: &str) -> utopia_ffi::EditorLine {
    utopia_ffi::EditorLine {
        id: utopia_core::BlockId::new().0,
        text: text.into(),
        depth: 0,
        kind: "bullet".into(),
        level: 0,
        checked: false,
        collapsed: false,
        deadline: None,
    }
}

fn editor_write(
    g: &Graph,
    before: &[utopia_ffi::EditorLine],
    after: &[utopia_ffi::EditorLine],
    typing_in: Option<&str>,
) -> String {
    g.editor_apply(
        utopia_ffi::EditorTarget::Day {
            date: "2026-12-25".into(),
        },
        before.to_vec(),
        after.to_vec(),
        false,
        typing_in.map(str::to_string),
    )
    .unwrap()
}

fn editor_texts(g: &Graph, page: &str) -> Vec<String> {
    let pages = g.editor_pages().unwrap();
    let rows = &pages.iter().find(|p| p.id == page).unwrap().rows;
    rows.iter().map(|r| r.line.text.clone()).collect()
}

#[test]
fn s2_3_7_an_edit_made_before_the_other_devices_edit_arrives_keeps_both() {
    let relay = Relay::start();
    let (phone, mac) = (device(), device());
    let start = vec![editor_line("one"), editor_line("two"), editor_line("three")];
    let page = editor_write(&phone, &[], &start, None);
    pushed(sync(&phone, &relay, Some(SECRET)));
    pushed(sync(&mac, &relay, Some(SECRET)));

    let mut remote = start.clone();
    remote[0].text = "zero one".into();
    remote.remove(1);
    remote.push(editor_line("from the mac"));
    editor_write(&mac, &start, &remote, None);
    pushed(sync(&mac, &relay, Some(SECRET)));
    pushed(sync(&phone, &relay, Some(SECRET)));

    let mut stale = start.clone();
    stale[0].text = "one!".into();
    stale[1].text = "two, still typing".into();
    editor_write(&phone, &start, &stale, None);
    pushed(sync(&phone, &relay, Some(SECRET)));
    pushed(sync(&mac, &relay, Some(SECRET)));
    let want = ["zero one!", "two, still typing", "three", "from the mac"];
    assert_eq!(editor_texts(&phone, &page), want);
    assert_eq!(editor_texts(&mac, &page), want);
}

#[test]
fn ac_3_2_a_link_makes_its_page_when_the_block_is_left_not_while_it_is_typed() {
    let phone = device();
    let mut line = editor_line("");
    let page = editor_write(&phone, &[], &[line.clone()], None);
    for text in ["See [[A]]", "See [[Al]]", "See [[Alpha]]"] {
        let before = line.clone();
        line.text = text.into();
        editor_write(&phone, &[before], &[line.clone()], Some(&line.id));
    }
    let titles = |g: &Graph| {
        let mut t: Vec<_> = g.editor_pages().unwrap().into_iter().collect();
        t.retain(|p| p.day.is_none());
        t.into_iter().map(|p| p.title).collect::<Vec<_>>()
    };
    assert!(titles(&phone).is_empty());
    phone.editor_commit(page, line.id).unwrap();
    assert_eq!(titles(&phone), ["Alpha"]);
}

#[test]
fn fr_2_9_reordering_and_nesting_keep_every_other_block_in_place() {
    let phone = device();
    let l: Vec<_> = ["a", "b", "c", "d"].map(editor_line).to_vec();
    let page = editor_write(&phone, &[], &l, None);
    let at = |ix: &[(usize, u32)]| -> Vec<_> {
        ix.iter()
            .map(|(i, depth)| utopia_ffi::EditorLine {
                depth: *depth,
                ..l[*i].clone()
            })
            .collect()
    };
    let mut before = l.clone();
    for order in [
        at(&[(3, 0), (0, 0), (1, 0), (2, 0)]),
        at(&[(0, 0), (3, 1), (2, 1), (1, 0)]),
        at(&[(2, 0), (1, 1), (0, 2), (3, 0)]),
        at(&[(1, 0), (3, 1), (0, 1)]),
        at(&[(0, 0), (2, 1), (1, 0), (3, 0)]),
    ] {
        editor_write(&phone, &before, &order, None);
        let pages = phone.editor_pages().unwrap();
        let rows = &pages.iter().find(|p| p.id == page).unwrap().rows;
        let got: Vec<_> = rows.iter().map(|r| r.line.clone()).collect();
        assert_eq!(got, order);
        before = order;
    }
}
