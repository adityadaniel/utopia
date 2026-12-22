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

fn seed_text_kinds(store: &mut Store) -> Seeded {
    let target = store.create_page("Ana").unwrap();
    let notes = store.create_page("Notes").unwrap();
    let heading = insert(
        store,
        &notes,
        None,
        None,
        "Plan the week with [[Ana]]",
        BlockKind::Heading(1),
        false,
    );
    let quote = insert(
        store,
        &notes,
        None,
        Some(&heading),
        "Boxes first, furniture last. [[Ana]]",
        BlockKind::Quote,
        false,
    );
    let script = insert(
        store,
        &notes,
        None,
        Some(&quote),
        "[[Ana]] wrote a script",
        BlockKind::Bullet,
        false,
    );
    insert(
        store,
        &notes,
        Some(&script),
        None,
        "python\nboxes = 42\nprint(boxes)",
        BlockKind::Code,
        false,
    );
    store.sync_index().unwrap();
    Seeded { target }
}

fn open_text_kinds(cx: &mut TestAppContext) -> &mut VisualTestContext {
    let seeded = std::cell::RefCell::new(None);
    let cx = setup_seeded(cx, |store| {
        *seeded.borrow_mut() = Some(seed_text_kinds(store))
    });
    let target = seeded.borrow_mut().take().expect("seeded").target;
    let ws = cx
        .update(|window, _| window.root::<Workspace>())
        .flatten()
        .expect("workspace root");
    cx.simulate_keystrokes("escape");
    ws.update_in(cx, |w, window, cx| {
        w.open(target, None, None, false, window, cx)
    });
    cx.run_until_parked();
    cx
}

fn find(cx: &mut VisualTestContext, pattern: impl Fn(usize) -> String) -> (usize, Bounds<Pixels>) {
    (0..60)
        .find_map(|ix| Some((ix, drawn(cx, pattern(ix))?)))
        .unwrap_or_else(|| panic!("{} was not rendered", pattern(0)))
}

#[gpui::test]
fn fr_2_13_a_heading_reference_keeps_the_reference_size(cx: &mut TestAppContext) {
    let cx = open_text_kinds(cx);
    let (ix, heading) = find(cx, |ix| format!("hit-heading-{ix}"));
    assert!(
        approx(heading.size.height, REFERENCE.line),
        "an H1 stays one Reference line, not a 28 px heading line: {heading:?}"
    );
    let text = bounds_of(cx, format!("hit-{ix}"));
    assert!(
        approx(heading.origin.x, f32::from(text.origin.x)),
        "a heading adds no inset: {heading:?} {text:?}"
    );
}

#[gpui::test]
fn fr_2_13_a_quote_reference_has_its_bar(cx: &mut TestAppContext) {
    let cx = open_text_kinds(cx);
    let (ix, quote) = find(cx, |ix| format!("hit-quote-{ix}"));
    let line = bounds_of(cx, format!("hit-{ix}"));
    assert!(
        approx(quote.origin.x - line.origin.x, 2. + 8.),
        "the 2 px bar and 8 px before the text: {quote:?} {line:?}"
    );
}

#[gpui::test]
fn fr_2_13_a_code_child_is_a_card(cx: &mut TestAppContext) {
    let cx = open_text_kinds(cx);
    let (ix, code) = find(cx, |ix| format!("hit-child-code-{ix}-0"));
    let card = bounds_of(cx, format!("hit-child-text-{ix}-0"));
    assert!(
        approx(code.origin.x - card.origin.x, 1. + 8.),
        "the code sits inside the card's border and padding: {code:?} {card:?}"
    );
    assert!(
        code.size.height >= px(2. * REFERENCE.line - 1.),
        "the two code lines below the language line are drawn: {code:?}"
    );
    assert!(
        card.size.height > code.size.height + px(REFERENCE.line - 1.),
        "the language name sits above the code: {code:?} {card:?}"
    );
}
