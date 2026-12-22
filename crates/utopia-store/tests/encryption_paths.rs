#![cfg(target_os = "macos")]

use std::collections::BTreeSet;
use std::path::Path;

use utopia_core::{outline, PageId};
use utopia_store::{is_encrypted, set_encryption, Store};

const PASS: &str = "hunter2 horse";

fn write(s: &mut Store, page: &PageId, text: &str) {
    let plan = outline::append_block(s.page_state(page).unwrap(), None);
    let id = s.execute_plan(page, plan, None).unwrap().unwrap().block;
    s.set_block_text(page, &id, text, None, None).unwrap();
    s.commit_block(page, &id).unwrap();
}

fn seed(path: &Path, text: &str) {
    let mut s = Store::open(path).unwrap();
    let p = s.create_page("Diary").unwrap();
    write(&mut s, &p, text);
    s.flush().unwrap();
}

fn entries(dir: &Path) -> BTreeSet<String> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn ac_15_6_encryption_round_trips_whatever_the_graph_file_is_called() {
    for name in [
        "g.utopia",
        "notes",
        "notes.db",
        "x.utopia-rekey",
        "y.utopia-wal",
    ] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(name);
        seed(&path, "a private line");

        set_encryption(&path, None, Some(PASS)).unwrap();
        assert!(is_encrypted(&path), "{name}: encrypted");
        {
            let s = Store::open_with_key(&path, Some(PASS))
                .unwrap_or_else(|e| panic!("{name}: reopen with the key: {e}"));
            assert_eq!(s.search_blocks("private", 5).unwrap().len(), 1, "{name}");
        }
        set_encryption(&path, Some(PASS), None).unwrap();
        let s = Store::open(&path).unwrap();
        assert_eq!(s.search_blocks("private", 5).unwrap().len(), 1, "{name}");
        drop(s);

        let lock = format!("{name}.lock");
        assert_eq!(
            entries(dir.path()),
            BTreeSet::from([name.to_string(), lock]),
            "{name}: a re-key leaves nothing of its own behind"
        );
    }
}

#[test]
fn ac_15_6_encrypting_one_graph_leaves_a_sibling_graphs_wal_alone() {
    let dir = tempfile::tempdir().unwrap();
    let open = dir.path().join("notes.utopia");
    let other = dir.path().join("notes.db");
    let mut s = Store::open(&open).unwrap();
    let page = s.create_page("Open").unwrap();
    write(&mut s, &page, "still in the write-ahead log");
    s.flush().unwrap();
    let wal = dir.path().join("notes.utopia-wal");
    assert!(wal.exists(), "an open graph keeps its WAL");
    seed(&other, "the graph being encrypted");

    set_encryption(&other, None, Some(PASS)).unwrap();

    assert!(
        wal.exists(),
        "encrypting notes.db must not touch notes.utopia's WAL"
    );
    write(&mut s, &page, "written after the sibling was encrypted");
    s.flush().unwrap();
    drop(s);
    let s = Store::open(&open).unwrap();
    assert_eq!(s.search_blocks("write-ahead", 5).unwrap().len(), 1);
    assert_eq!(s.search_blocks("sibling", 5).unwrap().len(), 1);
}
