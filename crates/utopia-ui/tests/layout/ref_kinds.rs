use super::*;
use utopia_ui::theme::TODO_SIZE;

const DAY_LINK: &str = "[[November 2nd, 2026]]";

struct Seeded {
    target: PageId,
}

fn insert(
    store: &mut Store,
    page: &PageId,
    parent: Option<&BlockId>,
    after: Option<&BlockId>,
    text: &str,
    kind: BlockKind,
    checked: bool,
) -> BlockId {
    let id = BlockId::new();
    store
        .execute(
            page,
            vec![Command::InsertBlock {
                id: id.clone(),
                parent: parent.cloned(),
                after: after.cloned(),
                text: String::new(),
                kind,
            }],
            Default::default(),
        )
        .unwrap();
    store.set_block_text(page, &id, text, None, None).unwrap();
    store.commit_block(page, &id).unwrap();
    if checked {
        store.set_block_kind(page, &id, kind, true).unwrap();
    }
    id
}

fn seed_to_dos(store: &mut Store, link: &str) -> Seeded {
    let target = store.create_page("Ana").unwrap();
    let notes = store.create_page("Notes").unwrap();
    let open = insert(
        store,
        &notes,
        None,
        None,
        &format!("Pay rent {link}"),
        BlockKind::Todo,
        false,
    );
    let done = insert(
        store,
        &notes,
        None,
        Some(&open),
        &format!("Called the bank {link}"),
        BlockKind::Todo,
        true,
    );
    let plan = insert(
        store,
        &notes,
        None,
        Some(&done),
        &format!("Plan the move with {link}"),
        BlockKind::Bullet,
        false,
    );
    insert(
        store,
        &notes,
        Some(&plan),
        None,
        "Book the van",
        BlockKind::Todo,
        false,
    );
    store.sync_index().unwrap();
    Seeded { target }
}

fn open_window<'a>(
    cx: &'a mut TestAppContext,
    link: &str,
) -> (&'a mut VisualTestContext, Entity<Workspace>, PageId) {
    let seeded = std::cell::RefCell::new(None);
    let cx = setup_seeded(cx, |store| {
        *seeded.borrow_mut() = Some(seed_to_dos(store, link))
    });
    let seeded = seeded.borrow_mut().take().expect("seeded");
    let ws = cx
        .update(|window, _| window.root::<Workspace>())
        .flatten()
        .expect("workspace root");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    (cx, ws, seeded.target)
}

fn drawn(cx: &mut VisualTestContext, sel: String) -> Option<Bounds<Pixels>> {
    let sel: &'static str = Box::leak(sel.into_boxed_str());
    cx.debug_bounds(sel)
}

fn to_do_rows(cx: &mut VisualTestContext, prefix: &str) -> Vec<usize> {
    cx.run_until_parked();
    (0..60)
        .filter(|ix| drawn(cx, format!("{prefix}-todo-{ix}")).is_some())
        .collect()
}

fn assert_box_on_first_line(boxed: Bounds<Pixels>, text: Bounds<Pixels>) {
    assert!(
        approx(boxed.size.width, TODO_SIZE) && approx(boxed.size.height, TODO_SIZE),
        "a TODO_SIZE box: {boxed:?}"
    );
    assert!(
        approx(
            text.origin.x - (boxed.origin.x + boxed.size.width),
            TODO_GAP
        ),
        "TODO_GAP between the box and the text: {boxed:?} {text:?}"
    );
    assert!(
        approx(
            boxed.origin.y - text.origin.y,
            (REFERENCE.line - TODO_SIZE) / 2.
        ),
        "the box is centred on the text's first line: {boxed:?} {text:?}"
    );
}

fn assert_two_to_do_hits(cx: &mut VisualTestContext, prefix: &str) {
    let rows = to_do_rows(cx, prefix);
    assert_eq!(
        rows.len(),
        2,
        "the open and the done to-do draw a box, the bullet does not: {rows:?}"
    );
    for ix in rows {
        let boxed = bounds_of(cx, format!("{prefix}-todo-{ix}"));
        let text = bounds_of(cx, format!("{prefix}-{ix}"));
        assert_box_on_first_line(boxed, text);
    }
}

#[gpui::test]
fn ac_le_2_a_to_do_reference_draws_its_checkbox(cx: &mut TestAppContext) {
    let (cx, ws, target) = open_window(cx, "[[Ana]]");
    ws.update_in(cx, |w, window, cx| {
        w.open(target, None, None, false, window, cx)
    });
    assert_two_to_do_hits(cx, "hit");
    let (ix, child) = (0..60)
        .find_map(|ix| Some((ix, drawn(cx, format!("hit-child-todo-{ix}-0"))?)))
        .expect("the to-do child draws a box");
    let text = bounds_of(cx, format!("hit-child-text-{ix}-0"));
    assert_box_on_first_line(child, text);
}

#[gpui::test]
fn ac_le_2_scheduled_to_dos_in_the_feed_draw_their_checkbox(cx: &mut TestAppContext) {
    let (cx, _, _) = open_window(cx, DAY_LINK);
    assert_two_to_do_hits(cx, "hit");
}

#[gpui::test]
fn ac_le_11_the_sidebar_references_draw_the_checkbox(cx: &mut TestAppContext) {
    let (cx, ws, target) = open_window(cx, "[[Ana]]");
    ws.update_in(cx, |w, window, cx| {
        w.open(target, None, None, false, window, cx)
    });
    cx.simulate_keystrokes("escape cmd-shift-\\");
    assert_two_to_do_hits(cx, "ref-block");
}
