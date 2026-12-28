use chrono::NaiveDate;
use utopia_core::outline;
use utopia_core::{BlockId, BlockKind, PageId};
use utopia_store::Store;

fn store() -> (Store, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::open(dir.path().join("g.utopia")).unwrap();
    s.set_today(NaiveDate::from_ymd_opt(2026, 11, 2));
    (s, dir)
}

fn write(s: &mut Store, page: &PageId, text: &str) -> BlockId {
    let plan = outline::append_block(s.page_state(page).unwrap(), None);
    let id = s.execute_plan(page, plan, None).unwrap().unwrap().block;
    s.set_block_text(page, &id, text, None, None).unwrap();
    s.commit_block(page, &id).unwrap();
    id
}

fn rows(s: &mut Store, page: &PageId) -> Vec<(String, BlockKind, bool)> {
    let st = s.page_state(page).unwrap().clone();
    st.live_preorder()
        .into_iter()
        .map(|(id, _)| {
            let b = st.block(&id).unwrap();
            (b.text.clone(), b.kind, b.checked)
        })
        .collect()
}

fn doctor_ok(s: &mut Store) {
    let r = s.doctor().unwrap();
    assert!(r.is_ok(), "{:#?}", r.problems);
}

#[test]
fn fr_2_13_a_template_with_literal_markers_inserts_real_kinds() {
    let (mut s, _d) = store();
    let books = s.create_page("templates/books").unwrap();
    for text in [
        "Author::",
        "### Summary",
        "[x] read",
        "> quote",
        "### Notes",
    ] {
        write(&mut s, &books, text);
    }
    let page = s.create_page("The Myth of Sisyphus").unwrap();
    let first = write(&mut s, &page, "intro");
    s.apply_template(&page, None, Some(&first), &books).unwrap();
    assert_eq!(
        rows(&mut s, &page),
        vec![
            ("intro".into(), BlockKind::Bullet, false),
            ("Author::".into(), BlockKind::Bullet, false),
            ("Summary".into(), BlockKind::Heading(3), false),
            ("read".into(), BlockKind::Todo, true),
            ("quote".into(), BlockKind::Quote, false),
            ("Notes".into(), BlockKind::Heading(3), false),
        ]
    );
    assert_eq!(
        rows(&mut s, &books)[1],
        ("### Summary".into(), BlockKind::Bullet, false),
        "the template page itself is not rewritten"
    );
    s.undo().unwrap();
    assert_eq!(rows(&mut s, &page).len(), 1, "one undo step");
    doctor_ok(&mut s);
}

#[test]
fn fr_2_20_choosing_heading_3_on_a_literal_marker_repairs_the_block_in_one_undo() {
    let (mut s, _d) = store();
    let page = s.create_page("The Myth of Sisyphus").unwrap();
    let b = write(&mut s, &page, "### Summary");
    s.set_block_kind(&page, &b, BlockKind::Heading(3), false)
        .unwrap();
    assert_eq!(
        rows(&mut s, &page),
        vec![("Summary".into(), BlockKind::Heading(3), false)]
    );
    s.undo().unwrap();
    assert_eq!(
        rows(&mut s, &page),
        vec![("### Summary".into(), BlockKind::Bullet, false)]
    );
    doctor_ok(&mut s);
}

#[test]
fn fr_2_13_a_tick_and_a_marker_of_another_kind_leave_the_text() {
    let (mut s, _d) = store();
    let page = s.create_page("Notes").unwrap();
    let b = write(&mut s, &page, "[ ] literal");
    s.set_block_kind(&page, &b, BlockKind::Todo, false).unwrap();
    s.set_block_kind(&page, &b, BlockKind::Todo, true).unwrap();
    assert_eq!(
        rows(&mut s, &page),
        vec![("literal".into(), BlockKind::Todo, true)]
    );
    let q = write(&mut s, &page, "> kept");
    s.set_block_kind(&page, &q, BlockKind::Heading(1), false)
        .unwrap();
    assert_eq!(
        rows(&mut s, &page)[1],
        ("> kept".into(), BlockKind::Heading(1), false)
    );
}
