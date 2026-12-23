use utopia_core::{BlockId, BlockKind, Command};
use utopia_store::{EditOpts, Store};

#[test]
fn e1_doctor_reports_a_parent_cycle_in_the_block_index() {
    let dir = tempfile::tempdir().unwrap();
    let graph = dir.path().join("g.utopia");
    let (a, b) = (BlockId::new(), BlockId::new());
    {
        let mut s = Store::open(&graph).unwrap();
        let page = s.create_page("Cycle").unwrap();
        let insert = |id: &BlockId, parent: Option<&BlockId>| Command::InsertBlock {
            id: id.clone(),
            parent: parent.cloned(),
            after: None,
            text: "x".into(),
            kind: BlockKind::Bullet,
        };
        s.execute(
            &page,
            vec![insert(&a, None), insert(&b, Some(&a))],
            EditOpts::default(),
        )
        .unwrap();
        assert!(s.doctor().unwrap().is_ok());
    }
    rusqlite::Connection::open(&graph)
        .unwrap()
        .execute(
            "UPDATE block SET parent_id=?1 WHERE id=?2",
            [b.as_str(), a.as_str()],
        )
        .unwrap();
    let report = Store::open(&graph).unwrap().doctor().unwrap();
    assert!(
        report
            .problems
            .iter()
            .any(|p| p == &format!("invariant 3: cycle through {a}")),
        "{:#?}",
        report.problems
    );
}
