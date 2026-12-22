use chrono::NaiveDate;
use utopia_core::outline;
use utopia_core::{BlockId, BlockKind, PageId};
use utopia_store::{RefHit, Store};

fn store() -> (Store, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::open(dir.path().join("g.utopia")).unwrap();
    s.set_today(NaiveDate::from_ymd_opt(2026, 11, 2));
    (s, dir)
}

fn write_under(s: &mut Store, page: &PageId, parent: Option<&BlockId>, text: &str) -> BlockId {
    let plan = outline::append_block(s.page_state(page).unwrap(), parent);
    let id = s.execute_plan(page, plan, None).unwrap().unwrap().block;
    s.set_block_text(page, &id, text, None, None).unwrap();
    s.commit_block(page, &id).unwrap();
    id
}

fn kinded(
    s: &mut Store,
    page: &PageId,
    parent: Option<&BlockId>,
    text: &str,
    kind: BlockKind,
    checked: bool,
) -> BlockId {
    let id = write_under(s, page, parent, text);
    s.set_block_kind(page, &id, kind, checked).unwrap();
    id
}

fn referencing_kinds() -> [(BlockKind, bool); 7] {
    [
        (BlockKind::Bullet, false),
        (BlockKind::Todo, false),
        (BlockKind::Todo, true),
        (BlockKind::Heading(1), false),
        (BlockKind::Heading(2), false),
        (BlockKind::Heading(3), false),
        (BlockKind::Quote, false),
    ]
}

fn state_of(hits: &[RefHit], block: &BlockId) -> (BlockKind, bool) {
    let hit = hits
        .iter()
        .find(|h| h.block == *block)
        .unwrap_or_else(|| panic!("no hit for {block}"));
    (hit.kind, hit.checked)
}

#[test]
fn fr_2_13_linked_references_carry_kind_and_done_state() {
    let (mut s, _d) = store();
    let target = s.create_page("Target").unwrap();
    let src = s.create_page("Source").unwrap();
    let mut expected = Vec::new();
    for (n, (kind, checked)) in referencing_kinds().into_iter().enumerate() {
        let id = kinded(
            &mut s,
            &src,
            None,
            &format!("{n} [[Target]]"),
            kind,
            checked,
        );
        expected.push((id, kind, checked));
    }
    let numbered = write_under(&mut s, &src, None, "counted [[Target]]");
    s.set_block_kind(&src, &numbered, BlockKind::Numbered, false)
        .unwrap();
    expected.push((numbered, BlockKind::Numbered, false));
    s.sync_index().unwrap();

    let refs = s.linked_references(&target, &Default::default()).unwrap();
    let hits: Vec<RefHit> = refs.groups.into_iter().flat_map(|g| g.hits).collect();
    assert_eq!(hits.len(), expected.len());
    for (id, kind, checked) in &expected {
        assert_eq!(state_of(&hits, id), (*kind, *checked), "{kind:?}");
    }
    assert!(s.doctor().unwrap().is_ok());
}

#[test]
fn fr_1_12_scheduled_to_do_carries_its_done_state() {
    let (mut s, _d) = store();
    let (day, _) = s
        .open_daily(NaiveDate::from_ymd_opt(2026, 11, 5).unwrap())
        .unwrap();
    let src = s.create_page("Plans").unwrap();
    let open = kinded(
        &mut s,
        &src,
        None,
        "Ship it [[November 5th, 2026]]",
        BlockKind::Todo,
        false,
    );
    let done = kinded(
        &mut s,
        &src,
        None,
        "Book it [[November 5th, 2026]]",
        BlockKind::Todo,
        true,
    );
    s.sync_index().unwrap();

    let refs = s.linked_references(&day, &Default::default()).unwrap();
    let hits: Vec<RefHit> = refs.groups.into_iter().flat_map(|g| g.hits).collect();
    assert_eq!(state_of(&hits, &open), (BlockKind::Todo, false));
    assert_eq!(state_of(&hits, &done), (BlockKind::Todo, true));
}

#[test]
fn fr_2_13_block_backlinks_carry_kind_and_done_state() {
    let (mut s, _d) = store();
    let page = s.create_page("Notes").unwrap();
    let target = write_under(&mut s, &page, None, "the target");
    let mut expected = Vec::new();
    for (kind, checked) in referencing_kinds() {
        let text = format!("see (({}))", target.as_str());
        let id = kinded(&mut s, &page, None, &text, kind, checked);
        expected.push((id, kind, checked));
    }
    s.sync_index().unwrap();

    let hits = s.block_backlinks(&target).unwrap();
    assert_eq!(hits.len(), expected.len());
    for (id, kind, checked) in &expected {
        assert_eq!(state_of(&hits, id), (*kind, *checked), "{kind:?}");
    }
}

#[test]
fn fr_2_13_a_hit_serializes_its_kind_as_the_api_names_it() {
    let (mut s, _d) = store();
    let target = s.create_page("Target").unwrap();
    let src = s.create_page("Source").unwrap();
    kinded(
        &mut s,
        &src,
        None,
        "[[Target]]",
        BlockKind::Heading(2),
        false,
    );
    kinded(&mut s, &src, None, "[[Target]] too", BlockKind::Todo, true);
    s.sync_index().unwrap();

    let refs = s.linked_references(&target, &Default::default()).unwrap();
    let json = serde_json::to_value(&refs).unwrap();
    let hits = json["groups"][0]["hits"].as_array().unwrap();
    assert_eq!(hits[0]["kind"], "heading");
    assert_eq!(hits[0]["heading"], 2);
    assert_eq!(hits[0]["checked"], false);
    assert_eq!(hits[1]["kind"], "todo");
    assert!(hits[1]["heading"].is_null());
    assert_eq!(hits[1]["checked"], true);
}

#[test]
fn fr_2_13_a_code_block_is_never_a_referencing_block() {
    let (mut s, _d) = store();
    let target = s.create_page("Target").unwrap();
    let src = s.create_page("Source").unwrap();
    kinded(&mut s, &src, None, "[[Target]]", BlockKind::Code, false);
    s.sync_index().unwrap();

    let refs = s.linked_references(&target, &Default::default()).unwrap();
    assert_eq!(refs.total, 0);
}

#[test]
fn fr_2_13_reference_children_carry_kind_and_done_state() {
    let (mut s, _d) = store();
    let src = s.create_page("Source").unwrap();
    let parent = write_under(&mut s, &src, None, "the plan for [[Target]]");
    let mut expected = Vec::new();
    for (n, (kind, checked)) in referencing_kinds()
        .into_iter()
        .chain([(BlockKind::Code, false), (BlockKind::Numbered, false)])
        .enumerate()
    {
        let id = kinded(
            &mut s,
            &src,
            Some(&parent),
            &format!("child {n}"),
            kind,
            checked,
        );
        expected.push((id, format!("child {n}"), kind, checked));
    }
    s.sync_index().unwrap();

    let all = s
        .ref_children(std::slice::from_ref(&parent), usize::MAX)
        .unwrap()
        .remove(&parent)
        .unwrap();
    assert_eq!(all.total, expected.len());
    let got: Vec<_> = all
        .shown
        .iter()
        .map(|c| (c.block.clone(), c.text.clone(), c.kind, c.checked))
        .collect();
    assert_eq!(got, expected, "in outline order, each with its kind");

    let folded = s
        .ref_children(std::slice::from_ref(&parent), 3)
        .unwrap()
        .remove(&parent)
        .unwrap();
    assert_eq!(folded.shown.len(), 3);
    assert_eq!(folded.shown[2].kind, BlockKind::Todo);
    assert!(folded.shown[2].checked, "the done to-do is the third child");
    assert!(s.doctor().unwrap().is_ok());
}
