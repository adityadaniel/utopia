use utopia_core::command::PageMeta;
use utopia_core::outline::{self, Plan, TreeRow, MAX_DROP_DEPTH};
use utopia_core::{BlockId, BlockKind, Command, DomainError, PageState};

fn apply(st: &mut PageState, plan: &Plan) {
    for c in &plan.cmds {
        st.apply(c, 0).expect("a plan the outline made applies");
    }
}

fn insert(st: &mut PageState, parent: Option<&BlockId>, text: &str) -> BlockId {
    let id = BlockId::new();
    st.apply(
        &Command::InsertBlock {
            id: id.clone(),
            parent: parent.cloned(),
            after: st.last_child(parent, false),
            text: text.into(),
            kind: BlockKind::Bullet,
        },
        0,
    )
    .expect("insert into a live parent");
    id
}

fn chain(st: &mut PageState, levels: usize) -> Vec<BlockId> {
    let mut ids: Vec<BlockId> = Vec::new();
    for d in 0..levels {
        let id = insert(st, ids.last(), &format!("d{d}"));
        ids.push(id);
    }
    ids
}

fn page() -> PageState {
    PageState::new("p".into(), PageMeta::default())
}

fn depth_of(st: &PageState, text: &str) -> usize {
    st.live_preorder()
        .into_iter()
        .find(|(id, _)| st.block(id).is_some_and(|b| b.text == text))
        .map(|(_, d)| d)
        .unwrap_or_else(|| panic!("no live block {text:?}"))
}

#[test]
fn prd_6_1_tab_indents_past_twelve_levels() {
    let mut st = page();
    let mut ids = Vec::new();
    for d in 0..15 {
        ids.push(insert(&mut st, None, &format!("s{d}")));
    }
    for (k, id) in ids.iter().enumerate().skip(1) {
        for _ in 0..k {
            let plan = outline::indent(&st, id).expect("Tab has no depth ceiling");
            apply(&mut st, &plan);
        }
    }
    assert_eq!(depth_of(&st, "s14"), 14);
}

#[test]
fn prd_6_1_paste_nests_past_twelve_levels() {
    let mut st = page();
    let root = insert(&mut st, None, "");
    let text: String = (0..15)
        .map(|d| format!("{}- p{d}\n", "  ".repeat(d)))
        .collect();
    let plan = outline::paste(&st, &root, 0..0, &text).expect("paste has no depth ceiling");
    apply(&mut st, &plan);
    assert_eq!(depth_of(&st, "p14"), 14);
}

#[test]
fn fr_2_9_vim_join_moves_children_past_twelve_levels() {
    let mut st = page();
    let ids = chain(&mut st, 11);
    let under = ids.last().cloned();
    let x = insert(&mut st, under.as_ref(), "x");
    let y = insert(&mut st, under.as_ref(), "y");
    let z = insert(&mut st, Some(&y), "z");
    insert(&mut st, Some(&z), "w");
    let plan = outline::join_next(&st, &x, 1, None, &|_| false, 0)
        .expect("J is not drag-and-drop: FR-2.9 does not refuse it");
    apply(&mut st, &plan);
    assert_eq!(depth_of(&st, "x y"), 11);
    assert_eq!(depth_of(&st, "z"), 12);
    assert_eq!(depth_of(&st, "w"), 13);
}

#[test]
fn fr_2_9_vim_put_lands_past_twelve_levels() {
    let mut st = page();
    let ids = chain(&mut st, 12);
    let tree: Vec<TreeRow> = (0..3)
        .map(|d| TreeRow {
            depth: d,
            text: format!("t{d}"),
            kind: BlockKind::Bullet,
            checked: false,
        })
        .collect();
    let plan = outline::insert_tree_after(&st, &ids[11], &tree, false, 1)
        .expect("p is not drag-and-drop: FR-2.9 does not refuse it");
    apply(&mut st, &plan);
    assert_eq!(depth_of(&st, "t0"), 11);
    assert_eq!(depth_of(&st, "t2"), 13);
}

#[test]
fn fr_2_9_vim_put_of_a_cut_lands_past_twelve_levels() {
    let mut st = page();
    let ids = chain(&mut st, 12);
    let c0 = insert(&mut st, None, "c0");
    let c1 = insert(&mut st, Some(&c0), "c1");
    let c2 = insert(&mut st, Some(&c1), "c2");
    let cut = vec![c0, c1, c2];
    st.apply(
        &Command::SetDeleted {
            ids: cut.clone(),
            deleted_at: Some(1),
        },
        1,
    )
    .unwrap();
    let plan = outline::restore_after(&st, &cut, &ids[11], false)
        .expect("p of a cut is not drag-and-drop: FR-2.9 does not refuse it");
    apply(&mut st, &plan);
    assert_eq!(depth_of(&st, "c0"), 11);
    assert_eq!(depth_of(&st, "c2"), 13);
}

#[test]
fn fr_2_9_drag_and_drop_still_refuses_past_twelve_levels() {
    let mut st = page();
    let ids = chain(&mut st, MAX_DROP_DEPTH);
    let leaf = insert(&mut st, None, "leaf");
    assert_eq!(
        outline::drop_to(&st, &leaf, Some(&ids[11]), None),
        Err(DomainError::TooDeep),
        "a drop onto the twelfth level would make a thirteenth"
    );
    assert!(outline::drop_to(&st, &leaf, Some(&ids[10]), None).is_ok());
    assert!(matches!(
        outline::drop_to(&st, &ids[0], Some(&ids[1]), None),
        Err(DomainError::CycleDetected(_))
    ));
}

#[test]
fn mc_8_append_outline_nests_past_twelve_levels() {
    let mut st = page();
    let ids = chain(&mut st, MAX_DROP_DEPTH);
    let items: Vec<(usize, String)> = (0..15).map(|d| (d, format!("o{d}"))).collect();
    let plan = outline::append_outline(&st, Some(&ids[11]), None, &items)
        .expect("an outline write is not drag-and-drop (PRD 6.1)");
    apply(&mut st, &plan);
    assert_eq!(depth_of(&st, "o0"), 12);
    assert_eq!(depth_of(&st, "o14"), 26);
}

#[test]
fn mc_8_move_to_goes_past_twelve_levels_but_not_into_its_own_subtree() {
    let mut st = page();
    let ids = chain(&mut st, MAX_DROP_DEPTH);
    let leaf = insert(&mut st, None, "leaf");
    insert(&mut st, Some(&leaf), "leaf child");
    let plan = outline::move_to(&st, &leaf, Some(&ids[11]), None)
        .expect("a move is not drag-and-drop (PRD 6.1)");
    apply(&mut st, &plan);
    assert_eq!(depth_of(&st, "leaf child"), 13);
    assert!(matches!(
        outline::move_to(&st, &ids[0], Some(&ids[5]), None),
        Err(DomainError::CycleDetected(_))
    ));
}
