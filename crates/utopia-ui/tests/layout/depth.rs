use super::*;

fn seed_nested_page(store: &mut Store, depth: usize) -> PageId {
    let page = store.create_page("Deep").unwrap();
    let mut parent = store.ensure_first_block(&page).unwrap();
    store
        .set_block_text(&page, &parent, "level 0", None, None)
        .unwrap();
    store.commit_block(&page, &parent).unwrap();
    for level in 1..=depth {
        let st = store.page_state(&page).unwrap().clone();
        let plan = outline::append_block(&st, Some(&parent));
        let block = store
            .execute_plan(&page, plan, None)
            .unwrap()
            .unwrap()
            .block;
        store
            .set_block_text(&page, &block, &format!("level {level}"), None, None)
            .unwrap();
        store.commit_block(&page, &block).unwrap();
        parent = block;
    }
    store.sync_index().unwrap();
    page
}

#[gpui::test]
fn deep_blocks_stay_inside_a_narrow_sidebar_pane(cx: &mut TestAppContext) {
    let page = std::cell::RefCell::new(None);
    let cx = setup_seeded(cx, |store| {
        *page.borrow_mut() = Some(seed_nested_page(store, 8))
    });
    let page = page.borrow_mut().take().expect("seeded page");
    let ws = cx
        .update(|window, _| window.root::<Workspace>())
        .flatten()
        .expect("workspace root");
    ws.update_in(cx, |w, window, cx| {
        w.open(page, None, None, true, window, cx)
    });
    cx.run_until_parked();
    let side = bounds(cx, "right-sidebar");
    let deep = bounds(cx, "content-9");
    assert!(
        deep.origin.x >= side.origin.x,
        "a deeply nested row starts inside the pane: {deep:?} {side:?}"
    );
    assert!(
        deep.origin.x + deep.size.width <= side.origin.x + side.size.width + px(0.5),
        "a deeply nested row stays inside the pane: {deep:?} {side:?}"
    );
    assert!(
        deep.size.width >= px(80.),
        "the deepest row still has readable width: {deep:?}"
    );
}

#[gpui::test]
fn prd_6_1_a_block_past_twelve_levels_sits_at_the_twelfth_indent_with_a_depth_badge(
    cx: &mut TestAppContext,
) {
    let page = std::cell::RefCell::new(None);
    let cx = setup_seeded(cx, |store| {
        *page.borrow_mut() = Some(seed_nested_page(store, 13))
    });
    let page = page.borrow_mut().take().expect("seeded page");
    let ws = cx
        .update(|window, _| window.root::<Workspace>())
        .flatten()
        .expect("workspace root");
    ws.update_in(cx, |w, window, cx| {
        w.open(page, None, None, false, window, cx)
    });
    cx.run_until_parked();
    let d11 = bounds(cx, "content-12");
    let d12 = bounds(cx, "content-13");
    let d13 = bounds(cx, "content-14");
    assert!(
        d12.origin.x > d11.origin.x,
        "levels up to twelve still step in: {d11:?} {d12:?}"
    );
    assert!(
        approx(d13.origin.x, f32::from(d12.origin.x)),
        "a block past twelve levels keeps the twelfth indent: {d12:?} {d13:?}"
    );
    let badge = bounds(cx, "depth-badge-14");
    assert!(
        badge.origin.x >= d13.origin.x + d13.size.width - px(0.5),
        "the badge comes after the text: {d13:?} {badge:?}"
    );
    assert!(
        cx.debug_bounds("depth-badge-13").is_none(),
        "a block at the twelfth indent needs no badge"
    );
}
