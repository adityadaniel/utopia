use utopia_core::outline::MAX_DROP_DEPTH;
use utopia_core::{BlockId, BlockKind, Command, DomainError, PageId};
use utopia_store::{Store, StoreError};

fn insert(s: &mut Store, page: &PageId, parent: Option<&BlockId>, text: &str) -> BlockId {
    let id = BlockId::new();
    let after = s.page_state(page).unwrap().last_child(parent, false);
    s.execute(
        page,
        vec![Command::InsertBlock {
            id: id.clone(),
            parent: parent.cloned(),
            after,
            text: text.into(),
            kind: BlockKind::Bullet,
        }],
        Default::default(),
    )
    .unwrap();
    id
}

fn chain(s: &mut Store, page: &PageId, levels: usize) -> Vec<BlockId> {
    let mut ids: Vec<BlockId> = Vec::new();
    for d in 0..levels {
        let id = insert(s, page, ids.last(), &format!("d{d}"));
        ids.push(id);
    }
    ids
}

#[test]
fn fr_2_9_a_drag_to_another_page_past_twelve_levels_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::open(dir.path().join("graph.utopia")).unwrap();
    let dst = s.create_page("Deep").unwrap();
    let ids = chain(&mut s, &dst, MAX_DROP_DEPTH);
    let src = s.create_page("Source").unwrap();
    let leaf = insert(&mut s, &src, None, "leaf");

    let r = s.drop_block_to_page(&src, &leaf, &dst, Some(&ids[11]), None);
    assert!(
        matches!(r, Err(StoreError::Domain(DomainError::TooDeep))),
        "a drop onto the twelfth level would make a thirteenth: {r:?}"
    );
    assert!(s.page_state(&src).unwrap().is_live(&leaf), "nothing moved");

    s.drop_block_to_page(&src, &leaf, &dst, Some(&ids[10]), None)
        .expect("a drop that lands on the twelfth level is allowed");
    assert_eq!(s.page_state(&dst).unwrap().depth(&leaf), 11);
}
