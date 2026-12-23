use utopia_api::{handle, Op};
use utopia_core::BlockKind;
use utopia_store::Store;

fn kinds(s: &mut Store, title: &str) -> Vec<(String, BlockKind, bool, usize)> {
    let page = s.find_page(title).unwrap().expect("the page");
    let st = s.page_state(&page).unwrap().clone();
    st.live_preorder()
        .into_iter()
        .map(|(id, depth)| {
            let b = st.block(&id).unwrap();
            (b.text.clone(), b.kind, b.checked, depth)
        })
        .collect()
}

#[test]
fn mc_8_an_outline_with_kinds_is_one_undo_step() {
    let mut s = Store::open_in_memory().unwrap();
    s.create_page("Plan").unwrap();
    let markdown =
        "- [ ] open\n  - [x] done\n- ## Section\n- > said\n- 1. step\n- ```rust\n  fn main() {}\n";
    let steps = s.undo_depth();
    handle(
        &mut s,
        Op::AppendOutline {
            title: "Plan".into(),
            markdown: markdown.into(),
            parent: None,
            create: false,
        },
    )
    .unwrap();
    assert_eq!(
        kinds(&mut s, "Plan"),
        vec![
            ("open".into(), BlockKind::Todo, false, 0),
            ("done".into(), BlockKind::Todo, true, 1),
            ("Section".into(), BlockKind::Heading(2), false, 0),
            ("said".into(), BlockKind::Quote, false, 0),
            ("step".into(), BlockKind::Numbered, false, 0),
            ("rust\nfn main() {}".into(), BlockKind::Code, false, 0),
        ]
    );
    assert_eq!(s.undo_depth(), steps + 1, "one undo step");
    s.undo().unwrap();
    assert!(kinds(&mut s, "Plan").iter().all(|r| r.0.is_empty()));
    assert!(s.doctor().unwrap().is_ok());
}
