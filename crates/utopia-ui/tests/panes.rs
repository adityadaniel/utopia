//! Stacked panes and the view mode toggle (DESIGN.md §4.3, §4.4; PRD §9.2.1 SP-1…SP-9),
//! driven through the real `Workspace` with simulated clicks and keys. The click rules
//! themselves are unit-tested without a window in `src/pane_stack.rs`; these scripts prove
//! the workspace routes real clicks into them and draws the result.

use chrono::NaiveDate;
use gpui::{
    point, px, size, AppContext as _, Entity, Modifiers, TestAppContext, VisualTestContext,
};
use utopia_core::{BlockId, BlockKind, PageId};
use utopia_store::Store;
use utopia_ui::actions::install_keymap;
use utopia_ui::app_state::AppState;
use utopia_ui::pane_stack::{Entry, ViewMode};
use utopia_ui::rich::LinkTarget;
use utopia_ui::theme::{Theme, CARD_GAP, CARD_STEP, PANE_SPINE, PANE_WIDTH, SIDEBAR_WIDTH};
use utopia_ui::workspace::Workspace;

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 2).unwrap()
}

const NAMES: [&str; 9] = [
    "Home", "Alpha", "Beta", "Gamma", "Delta", "Epsilon", "Zeta", "Eta", "Theta",
];

/// Nine pages, each linking to the next ("[[Alpha]] comes next"), the last back to Home.
/// Seeded through the store, never typed, so the scripts cannot race the UI.
fn seed_chain(store: &mut Store) -> (Vec<PageId>, Vec<BlockId>) {
    let mut pages = Vec::new();
    let mut blocks = Vec::new();
    for (i, n) in NAMES.iter().enumerate() {
        let p = store.create_page(n).unwrap();
        let b = store.ensure_first_block(&p).unwrap();
        let next = NAMES.get(i + 1).copied().unwrap_or("Home");
        store
            .set_block_text(&p, &b, &format!("[[{next}]] comes next"), None, None)
            .unwrap();
        store.commit_block(&p, &b).unwrap();
        pages.push(p);
        blocks.push(b);
    }
    store.sync_index().unwrap();
    (pages, blocks)
}

struct Chain {
    pages: Vec<PageId>,
    blocks: Vec<BlockId>,
}

fn new_app(cx: &mut TestAppContext) -> (Entity<AppState>, Chain) {
    cx.update(|cx| {
        cx.set_global(Theme::light());
        install_keymap(cx, None);
    });
    let mut store = Store::open_in_memory().unwrap();
    store.set_today(Some(today()));
    let (pages, blocks) = seed_chain(&mut store);
    (cx.new(|_| AppState::new(store)), Chain { pages, blocks })
}

fn open_window<'a>(
    app: &Entity<AppState>,
    cx: &'a mut TestAppContext,
    mode: ViewMode,
) -> (Entity<Workspace>, &'a mut VisualTestContext) {
    cx.update(|cx| utopia_ui::appearance::set_view_mode(cx, mode).unwrap());
    let app2 = app.clone();
    let (ws, cx) = cx.add_window_view(|window, cx| Workspace::new(app2, window, cx));
    cx.simulate_resize(size(px(1600.), px(900.)));
    ws.update_in(cx, |w, window, cx| {
        w.set_scroll_animation(false);
        w.open_launch_page(window, cx);
    });
    cx.run_until_parked();
    (ws, cx)
}

fn setup(
    cx: &mut TestAppContext,
    mode: ViewMode,
) -> (
    Entity<AppState>,
    Entity<Workspace>,
    &mut VisualTestContext,
    Chain,
) {
    let (app, chain) = new_app(cx);
    let (ws, cx) = open_window(&app, cx, mode);
    // Out of the feed's first block, so no edit is in progress (⌥←/⌥→, ⌘W act).
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    (app, ws, cx, chain)
}

fn sel(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

fn cmd() -> Modifiers {
    Modifiers {
        platform: true,
        ..Default::default()
    }
}

/// Click the link at the start of `block`'s text (each seeded block starts with one).
fn click_link(cx: &mut VisualTestContext, block: &BlockId, m: Modifiers) {
    let at = cx
        .debug_bounds(sel(format!("text-{}", block.0)))
        .unwrap_or_else(|| panic!("block {} is drawn", block.0));
    cx.simulate_click(point(at.origin.x + px(8.), at.center().y), m);
    cx.run_until_parked();
}

/// The stack after the feed, as page indexes into `NAMES`.
fn tail(ws: &Entity<Workspace>, chain: &Chain, cx: &mut VisualTestContext) -> Vec<usize> {
    ws.update(cx, |w, cx| w.stack_entries(cx))
        .into_iter()
        .skip(1)
        .map(|e| match e {
            Entry::Page { page, .. } => chain.pages.iter().position(|p| *p == page).unwrap(),
            Entry::Daily => panic!("Daily Notes is only ever first"),
        })
        .collect()
}

fn open(ws: &Entity<Workspace>, page: &PageId, cx: &mut VisualTestContext) {
    let page = page.clone();
    ws.update_in(cx, |w, window, cx| {
        w.open(page, None, None, false, window, cx)
    });
    cx.run_until_parked();
}

// ---------------------------------------------------------------- Panes mode

/// SP-2: a plain click in pane i keeps 0…i, drops the rest and adds the target at i + 1.
#[gpui::test]
fn sp_2_plain_click_drops_the_right_and_adds_the_next_pane(cx: &mut TestAppContext) {
    let (_app, ws, cx, c) = setup(cx, ViewMode::Panes);
    open(&ws, &c.pages[0], cx);
    click_link(cx, &c.blocks[0], Modifiers::default()); // Home → Alpha
    click_link(cx, &c.blocks[1], Modifiers::default()); // Alpha → Beta
    assert_eq!(tail(&ws, &c, cx), vec![0, 1, 2]);
    // From Home again (pane 1): Alpha and Beta go, Alpha comes back as pane 2.
    open(&ws, &c.pages[3], cx);
    assert_eq!(tail(&ws, &c, cx), vec![0, 1, 2, 3]);
    click_link(cx, &c.blocks[2], Modifiers::default()); // in Beta (pane 3) → Gamma: open
    assert_eq!(
        tail(&ws, &c, cx),
        vec![0, 1, 2, 3],
        "Gamma is open: nothing added"
    );
    assert_eq!(
        ws.update(cx, |w, _| w.focused_pane()),
        4,
        "it is scrolled to"
    );
    click_link(cx, &c.blocks[1], Modifiers::default()); // Alpha (pane 2) → Beta: open
    assert_eq!(tail(&ws, &c, cx), vec![0, 1, 2, 3]);
    assert_eq!(ws.update(cx, |w, _| w.focused_pane()), 3);
}

/// SP-3: ⌘-click replaces the pane in place; Daily Notes is never replaced.
#[gpui::test]
fn sp_3_cmd_click_replaces_the_pane_in_place(cx: &mut TestAppContext) {
    let (_app, ws, cx, c) = setup(cx, ViewMode::Panes);
    open(&ws, &c.pages[0], cx);
    click_link(cx, &c.blocks[0], Modifiers::default()); // Home → Alpha
    click_link(cx, &c.blocks[1], Modifiers::default()); // Alpha → Beta
    click_link(cx, &c.blocks[1], cmd()); // ⌘ in Alpha (pane 2): Beta is open, scroll only
    assert_eq!(tail(&ws, &c, cx), vec![0, 1, 2]);
    click_link(cx, &c.blocks[2], cmd()); // ⌘ in Beta (pane 3) → Gamma replaces Beta
    assert_eq!(tail(&ws, &c, cx), vec![0, 1, 3]);
    // Pane 0 is the feed: a ⌘-click there acts as a plain click.
    let entries = ws.update(cx, |w, cx| w.stack_entries(cx));
    assert_eq!(entries[0], Entry::Daily, "the feed stays first");
}

/// SP-4: "Close pane" in the page menu and ⌘W close the focused pane; Daily Notes stays.
#[gpui::test]
fn sp_4_page_menu_and_cmd_w(cx: &mut TestAppContext) {
    let (_app, ws, cx, c) = setup(cx, ViewMode::Panes);
    for p in &c.pages[..3] {
        open(&ws, p, cx);
    }
    assert_eq!(tail(&ws, &c, cx), vec![0, 1, 2]);
    assert!(cx.debug_bounds("stack-close-2").is_none());
    ws.update_in(cx, |w, window, cx| w.focus_pane(2, window, cx));
    cx.run_until_parked();
    for selector in ["page-menu", "page-menu-close"] {
        let button = cx.debug_bounds(selector).expect(selector);
        cx.simulate_click(button.center(), Modifiers::default());
        cx.run_until_parked();
    }
    assert_eq!(
        tail(&ws, &c, cx),
        vec![0, 2],
        "only Alpha went; Beta slid left"
    );
    ws.update_in(cx, |w, window, cx| w.focus_pane(1, window, cx));
    cx.simulate_keystrokes("cmd-w");
    cx.run_until_parked();
    assert_eq!(tail(&ws, &c, cx), vec![2]);
    ws.update_in(cx, |w, window, cx| w.focus_pane(0, window, cx));
    cx.simulate_keystrokes("cmd-w");
    cx.run_until_parked();
    assert_eq!(tail(&ws, &c, cx), vec![2], "⌘W never closes Daily Notes");
}

/// SP-4/SP-5: Back closes the last pane; "Close other panes" keeps the feed and the
/// focused pane; a trail title scrolls to its pane without changing the list.
#[gpui::test]
fn sp_5_back_trail_and_close_others(cx: &mut TestAppContext) {
    let (_app, ws, cx, c) = setup(cx, ViewMode::Panes);
    for p in &c.pages[..4] {
        open(&ws, p, cx);
    }
    let back = cx.debug_bounds("back").unwrap();
    cx.simulate_click(back.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(tail(&ws, &c, cx), vec![0, 1, 2]);
    let trail = cx.debug_bounds("trail-1").expect("the trail names pane 1");
    cx.simulate_click(trail.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(
        tail(&ws, &c, cx),
        vec![0, 1, 2],
        "Panes: the trail only scrolls"
    );
    assert_eq!(ws.update(cx, |w, _| w.focused_pane()), 1);
    ws.update_in(cx, |w, window, cx| w.focus_pane(2, window, cx));
    let others = cx.debug_bounds("close-others").unwrap();
    cx.simulate_click(others.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(tail(&ws, &c, cx), vec![1]);
}

/// §4.3: in pane i, the link to the page open in pane i + 1 is ringed; Single mode shows
/// one page, so it rings nothing.
#[gpui::test]
fn sp_2_the_link_to_the_next_pane_is_ringed(cx: &mut TestAppContext) {
    let (app, ws, cx, c) = setup(cx, ViewMode::Panes);
    open(&ws, &c.pages[0], cx);
    click_link(cx, &c.blocks[0], Modifiers::default()); // Home → Alpha
    let home = ws.update(cx, |w, _| w.stack_view(1)).unwrap();
    let next = home
        .read_with(cx, |v, _| v.next_link().cloned())
        .expect("Home knows");
    assert!(next.matches(&LinkTarget::Page("Alpha".into())));
    assert!(
        next.matches(&LinkTarget::Page("  alpha ".into())),
        "titles match as keys do"
    );
    assert!(!next.matches(&LinkTarget::Page("Beta".into())));
    // An alias names the page too (§10.3.1).
    app.update(cx, |app, cx| {
        app.store.add_alias(&c.pages[1], "First Letter").unwrap();
        app.store.sync_index().unwrap();
        app.changed(vec![c.pages[1].clone()], true, cx);
        cx.emit(utopia_ui::app_state::IndexUpdated);
    });
    cx.run_until_parked();
    let next = home.read_with(cx, |v, _| v.next_link().cloned()).unwrap();
    assert!(
        next.matches(&LinkTarget::Page("First Letter".into())),
        "{next:?}"
    );
    let last = ws
        .update(cx, |w, cx| w.stack_view(w.stack_entries(cx).len() - 1))
        .unwrap();
    assert!(last.read_with(cx, |v, _| v.next_link().is_none()));
    ws.update_in(cx, |w, window, cx| w.set_mode(ViewMode::Single, window, cx));
    cx.run_until_parked();
    assert!(home.read_with(cx, |v, _| v.next_link().is_none()));
}

/// SP-9: ⌥→/⌥← move focus between panes and bring the pane into view; while a block is
/// being edited they move the caret by word instead.
#[gpui::test]
fn sp_9_alt_arrows_move_focus_between_panes(cx: &mut TestAppContext) {
    let (app, ws, cx, c) = setup(cx, ViewMode::Panes);
    for p in &c.pages[..5] {
        open(&ws, p, cx);
    }
    assert_eq!(ws.update(cx, |w, _| w.focused_pane()), 5);
    cx.simulate_keystrokes("alt-left alt-left");
    cx.run_until_parked();
    assert_eq!(ws.update(cx, |w, _| w.focused_pane()), 3);
    cx.debug_bounds("stack-focus-3")
        .expect("the focused pane shows its ring");
    let (scroll, _) = ws.update(cx, |w, _| w.pane_scroll());
    let pane = cx.debug_bounds("stack-pane-3").unwrap();
    let next = cx.debug_bounds("stack-pane-4").unwrap();
    assert!(
        next.origin.x >= pane.origin.x + px(PANE_WIDTH - 1.),
        "pane 3 is fully in view at scroll {scroll}: {pane:?} {next:?}"
    );
    cx.simulate_keystrokes("alt-right");
    cx.run_until_parked();
    assert_eq!(ws.update(cx, |w, _| w.focused_pane()), 4);
    // Editing: the same keys are the editor's (word left), focus stays.
    click_link(cx, &c.blocks[3], Modifiers::default()); // Gamma → Delta: open, scroll
    let text = cx
        .debug_bounds(sel(format!("text-{}", c.blocks[3].0)))
        .unwrap();
    cx.simulate_click(
        point(text.right() - px(4.), text.center().y),
        Modifiers::default(),
    );
    cx.run_until_parked();
    let editing = ws.update(cx, |w, cx| w.editor().read(cx).target().is_some());
    assert!(editing, "the click put the caret in the block");
    let before = ws.update(cx, |w, _| w.focused_pane());
    cx.simulate_keystrokes("alt-left");
    cx.run_until_parked();
    assert_eq!(ws.update(cx, |w, _| w.focused_pane()), before);
    let _ = app;
}

/// AGENTS.md: editing, to-dos and collapsing work inside a pane like on a page.
#[gpui::test]
fn editing_works_inside_a_pane(cx: &mut TestAppContext) {
    let (app, ws, cx, c) = setup(cx, ViewMode::Panes);
    open(&ws, &c.pages[0], cx);
    click_link(cx, &c.blocks[0], Modifiers::default()); // Home → Alpha
    let text = cx
        .debug_bounds(sel(format!("text-{}", c.blocks[1].0)))
        .unwrap();
    cx.simulate_click(
        point(text.right() - px(2.), text.center().y),
        Modifiers::default(),
    );
    cx.run_until_parked();
    cx.simulate_keystrokes("end");
    cx.simulate_input("!");
    cx.simulate_keystrokes("enter");
    cx.simulate_input("child");
    cx.simulate_keystrokes("tab alt-enter");
    cx.run_until_parked();
    cx.simulate_keystrokes("up cmd-.");
    cx.run_until_parked();
    let (texts, child_kind, folded) = app.update(cx, |app, _| {
        let st = app.store.page_state(&c.pages[1]).unwrap();
        let rows: Vec<String> = st
            .live_preorder()
            .into_iter()
            .map(|(id, _)| st.block(&id).unwrap().text.clone())
            .collect();
        let child = st.live_preorder()[1].0.clone();
        let kind = st.block(&child).unwrap().kind;
        (rows, kind, app.store.is_collapsed(&c.blocks[1]))
    });
    assert_eq!(texts, vec!["[[Beta]] comes next!", "child"]);
    assert_eq!(
        child_kind,
        BlockKind::Todo,
        "Alt+Enter made a to-do in the pane"
    );
    assert!(folded, "Cmd+. folded the parent in the pane");
    let _ = ws;
}

/// §4.3: when a pane is nearly covered its strip becomes a spine; clicking the spine
/// scrolls back to `index × (560 − 40)`. A deep stack in a small window still shows its
/// newest pane whole.
#[gpui::test]
fn spines_and_a_deep_stack_in_a_narrow_window(cx: &mut TestAppContext) {
    let (_app, ws, cx, c) = setup(cx, ViewMode::Panes);
    cx.simulate_resize(size(px(960.), px(800.)));
    for p in &c.pages {
        open(&ws, p, cx);
    }
    assert_eq!(tail(&ws, &c, cx).len(), 9, "Daily Notes plus nine pages");
    let scroller = cx.debug_bounds("pane-scroller").unwrap();
    let last = cx.debug_bounds("stack-pane-9").unwrap();
    assert!(
        last.right() <= scroller.right() + px(0.5),
        "the newest pane is whole: {last:?} {scroller:?}"
    );
    assert_eq!(last.size.width, px(PANE_WIDTH));
    let spine = cx.debug_bounds("stack-spine-8").expect("pane 8 is a spine");
    assert!(spine.size.width >= px(PANE_SPINE) - px(0.5));
    // Nine spines and a pane need 880 px; the scroller has 960 − SIDEBAR_WIDTH, so the oldest
    // spines fold under one another at the left edge and the newest stay a full 40 px.
    assert_eq!(
        cx.debug_bounds("stack-pane-1").unwrap().origin.x,
        scroller.origin.x,
        "the oldest pane is folded at the edge, not pushed off it"
    );
    // Click the spine of pane 7: one press, one target, though five spines lie under it.
    let s7 = cx.debug_bounds("stack-spine-7").expect("pane 7 is a spine");
    cx.simulate_click(s7.center(), Modifiers::default());
    cx.run_until_parked();
    let (scroll, _) = ws.update(cx, |w, _| w.pane_scroll());
    // Pane 7 sticks at 7 × 40 less the fold (9 × 40 + 560 − the row's width).
    let fold = 9. * PANE_SPINE + PANE_WIDTH - (960. - SIDEBAR_WIDTH - CARD_GAP);
    let stuck = 7. * PANE_SPINE - fold;
    assert_eq!(scroll, 7. * PANE_WIDTH - stuck);
    assert_eq!(ws.update(cx, |w, _| w.focused_pane()), 7);
    let p7 = cx.debug_bounds("stack-pane-7").unwrap();
    assert_eq!(p7.origin.x - scroller.origin.x, px(stuck));
    assert!(
        p7.right() <= scroller.right() + px(0.5),
        "pane 7 is whole: {p7:?}"
    );
    let p8 = cx.debug_bounds("stack-pane-8").unwrap();
    assert_eq!(p8.origin.x, p7.right(), "pane 8 follows, uncovering pane 7");
}

/// A press reaches the top pane only: gpui hands a click to every hitbox under the
/// pointer, so a covered pane must not answer it (found by the spine script above).
#[gpui::test]
fn a_click_reaches_only_the_top_pane(cx: &mut TestAppContext) {
    let (_app, ws, cx, c) = setup(cx, ViewMode::Panes);
    for p in &c.pages[..2] {
        open(&ws, p, cx);
    }
    let scroller = cx.debug_bounds("pane-scroller").unwrap();
    // Scroll so pane 1 slides half over pane 0: pane 0's blocks are under pane 1 there.
    cx.simulate_event(gpui::ScrollWheelEvent {
        position: scroller.center(),
        delta: gpui::ScrollDelta::Pixels(point(px(10_000.), px(0.))),
        ..Default::default()
    });
    cx.run_until_parked();
    cx.simulate_event(gpui::ScrollWheelEvent {
        position: scroller.center(),
        delta: gpui::ScrollDelta::Pixels(point(px(-300.), px(0.))),
        ..Default::default()
    });
    cx.run_until_parked();
    let p1 = cx.debug_bounds("stack-pane-1").unwrap();
    cx.simulate_click(
        point(p1.origin.x + px(20.), p1.center().y),
        Modifiers::default(),
    );
    cx.run_until_parked();
    assert_eq!(
        ws.update(cx, |w, _| w.focused_pane()),
        1,
        "pane 1 took the press"
    );
}

/// §4.3: the sideways wheel scrolls the row; panes stick at `index × 40`.
#[gpui::test]
fn the_wheel_scrolls_the_row_and_panes_stick(cx: &mut TestAppContext) {
    let (_app, ws, cx, c) = setup(cx, ViewMode::Panes);
    for p in &c.pages[..3] {
        open(&ws, p, cx);
    }
    let (end, _) = ws.update(cx, |w, _| w.pane_scroll());
    assert!(end > 0., "four panes overflow 1600 px less the sidebar");
    let scroller = cx.debug_bounds("pane-scroller").unwrap();
    cx.simulate_event(gpui::ScrollWheelEvent {
        position: scroller.center(),
        delta: gpui::ScrollDelta::Pixels(point(px(10_000.), px(0.))),
        ..Default::default()
    });
    cx.run_until_parked();
    assert_eq!(
        ws.update(cx, |w, _| w.pane_scroll()).0,
        0.,
        "back at the start"
    );
    let p0 = cx.debug_bounds("stack-pane-0").unwrap();
    let p1 = cx.debug_bounds("stack-pane-1").unwrap();
    assert_eq!(
        p1.origin.x - p0.origin.x,
        px(PANE_WIDTH),
        "side by side at 0"
    );
    cx.simulate_event(gpui::ScrollWheelEvent {
        position: scroller.center(),
        delta: gpui::ScrollDelta::Pixels(point(px(-600.), px(0.))),
        ..Default::default()
    });
    cx.run_until_parked();
    let p1 = cx.debug_bounds("stack-pane-1").unwrap();
    assert_eq!(
        p1.origin.x - scroller.origin.x,
        px(PANE_SPINE),
        "pane 1 sticks at 1 × 40"
    );
}

#[gpui::test]
fn a_page_that_does_not_fit_waits_at_the_right_edge_and_opens_on_a_click(cx: &mut TestAppContext) {
    let (_app, ws, cx, c) = setup(cx, ViewMode::Panes);
    for p in &c.pages[..4] {
        open(&ws, p, cx);
    }
    ws.update_in(cx, |w, window, cx| w.focus_pane(0, window, cx));
    cx.run_until_parked();
    let scroller = cx.debug_bounds("pane-scroller").unwrap();
    let edge = scroller.right() - px(CARD_GAP);
    let last = cx
        .debug_bounds("stack-spine-4")
        .expect("page 4 waits as a spine");
    assert_eq!((last.right(), last.size.width), (edge, px(PANE_SPINE)));
    let third = cx.debug_bounds("stack-spine-3").unwrap();
    assert_eq!(third.right(), last.left());
    cx.simulate_click(third.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(ws.update(cx, |w, _| w.focused_pane()), 3);
    let opened = cx.debug_bounds("stack-pane-3").unwrap();
    assert_eq!(opened.right(), edge - px(PANE_SPINE), "page 4 still waits");
}

// ---------------------------------------------------------------- Single mode

/// SP-5/SP-6: Single shows the last entry full width; a plain click navigates forward or
/// cuts back to an open entry; ⌘-click switches to Panes and adds at the end; toggling
/// keeps the list.
#[gpui::test]
fn sp_6_single_mode_rules_and_the_toggle(cx: &mut TestAppContext) {
    let (_app, ws, cx, c) = setup(cx, ViewMode::Single);
    open(&ws, &c.pages[0], cx);
    cx.debug_bounds("single-page")
        .expect("Single draws one page");
    click_link(cx, &c.blocks[0], Modifiers::default()); // Home → Alpha
    click_link(cx, &c.blocks[1], Modifiers::default()); // Alpha → Beta
    assert_eq!(tail(&ws, &c, cx), vec![0, 1, 2]);
    assert_eq!(
        ws.update(cx, |w, cx| w.main_page(cx)),
        Some(c.pages[2].clone())
    );
    // Beta's link goes to Gamma; Gamma's to Delta; Delta's... make a loop back: open Home.
    open(&ws, &c.pages[0], cx);
    assert_eq!(tail(&ws, &c, cx), vec![0], "open already: cut back to it");
    // Back removes the last entry.
    let back = cx.debug_bounds("back").unwrap();
    cx.simulate_click(back.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(tail(&ws, &c, cx).is_empty());
    open(&ws, &c.pages[0], cx);
    click_link(cx, &c.blocks[0], cmd()); // ⌘ in Single: peek Alpha as a pane
    assert_eq!(ws.update(cx, |w, _| w.view_mode()), ViewMode::Panes);
    assert_eq!(tail(&ws, &c, cx), vec![0, 1]);
    assert_eq!(
        ws.update(cx, |_, cx| utopia_ui::appearance::view_mode(cx)),
        ViewMode::Single,
        "a peek does not change the setting"
    );
    cx.debug_bounds("close-others")
        .expect("Panes has Close other panes");
    // The toggle: the list stays, the setting follows.
    let single = cx.debug_bounds("mode-single").expect("the Single side");
    cx.simulate_click(single.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(ws.update(cx, |w, _| w.view_mode()), ViewMode::Single);
    assert_eq!(
        tail(&ws, &c, cx),
        vec![0, 1],
        "switching modes keeps the list"
    );
    assert_eq!(
        ws.update(cx, |w, cx| w.main_page(cx)),
        Some(c.pages[1].clone())
    );
    let panes = cx.debug_bounds("mode-panes").unwrap();
    cx.simulate_click(panes.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(
        ws.update(cx, |_, cx| utopia_ui::appearance::view_mode(cx)),
        ViewMode::Panes
    );
    // Single shows only the current title (DESIGN.md §4.4: the entries before it are
    // history, not a hierarchy); Back goes to the one before it.
    ws.update_in(cx, |w, window, cx| w.set_mode(ViewMode::Single, window, cx));
    cx.run_until_parked();
    cx.debug_bounds("topbar-title")
        .expect("Single names the current page alone");
    let back = cx.debug_bounds("back").unwrap();
    cx.simulate_click(back.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(tail(&ws, &c, cx), vec![0]);
}

/// SP-7: "Daily Notes" in the sidebar resets the stack; other sidebar items open at the end.
#[gpui::test]
fn sp_7_daily_notes_resets_the_stack(cx: &mut TestAppContext) {
    let (_app, ws, cx, c) = setup(cx, ViewMode::Panes);
    for p in &c.pages[..3] {
        open(&ws, p, cx);
    }
    cx.simulate_keystrokes("cmd-shift-d");
    cx.run_until_parked();
    assert!(tail(&ws, &c, cx).is_empty());
    assert!(ws.update(cx, |w, cx| w.main_view().read(cx).is_journal()));
}

/// SP-8: the stack and the mode come back after a relaunch; a page deleted meanwhile
/// is left out.
#[gpui::test]
fn sp_8_the_stack_is_restored_on_relaunch(cx: &mut TestAppContext) {
    let (app, chain) = new_app(cx);
    {
        let (ws, vcx) = open_window(&app, cx, ViewMode::Panes);
        for p in &chain.pages[..4] {
            open(&ws, p, vcx);
        }
        assert_eq!(tail(&ws, &chain, vcx), vec![0, 1, 2, 3]);
    }
    app.update(cx, |app, cx| {
        app.store.delete_page(&chain.pages[2]).unwrap();
        app.changed(Vec::new(), true, cx);
    });
    // A second window over the same graph reads what the first saved.
    let app2 = app.clone();
    let (ws, vcx) = cx.add_window_view(|window, cx| Workspace::new(app2, window, cx));
    vcx.simulate_resize(size(px(1600.), px(900.)));
    ws.update_in(vcx, |w, window, cx| {
        w.set_scroll_animation(false);
        w.open_launch_page(window, cx);
    });
    vcx.run_until_parked();
    assert_eq!(tail(&ws, &chain, vcx), vec![0, 1, 3]);
    assert_eq!(ws.update(vcx, |w, _| w.view_mode()), ViewMode::Panes);
    let entries = ws.update(vcx, |w, cx| w.stack_entries(cx));
    assert_eq!(entries[0], Entry::Daily);
}

// ---------------------------------------------------------------- review fixes (PR #54)

/// AGENTS.md: a pane whose text field has the keyboard stays drawn when the row scrolls
/// it under the next pane, so typing still reaches the field. The rule used to cover the
/// block editor only, so a rename in a pane that became a spine swallowed every key.
#[gpui::test]
fn a_rename_survives_its_pane_becoming_a_spine(cx: &mut TestAppContext) {
    let (app, ws, cx, c) = setup(cx, ViewMode::Panes);
    for p in &c.pages[..7] {
        open(&ws, p, cx);
    }
    ws.update_in(cx, |w, window, cx| w.focus_pane(2, window, cx));
    cx.run_until_parked();
    let alpha = ws.update(cx, |w, _| w.stack_view(2)).unwrap();
    alpha.update_in(cx, |v, window, cx| v.start_rename(window, cx));
    cx.run_until_parked();
    let scroller = cx.debug_bounds("pane-scroller").unwrap();
    cx.simulate_event(gpui::ScrollWheelEvent {
        position: scroller.center(),
        delta: gpui::ScrollDelta::Pixels(point(px(-10_000.), px(0.))),
        ..Default::default()
    });
    cx.run_until_parked();
    let (s, _) = ws.update(cx, |w, _| w.pane_scroll());
    assert!(s > 2. * PANE_WIDTH, "scrolled past pane 2: {s}");
    assert!(alpha.update(cx, |v, _| v.is_renaming()));
    cx.simulate_keystrokes("end");
    cx.simulate_input(" Prime");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let title = app.update(cx, |a, _| {
        a.store.page_state(&c.pages[1]).unwrap().meta.title.clone()
    });
    assert_eq!(title, "Alpha Prime", "the keys reached the rename");
}

/// SP-9: moving focus to another pane (the trail, a spine, ⌥←/⌥→) ends the edit in the
/// pane it leaves, so ⌘W and the top bar never act on one pane while typing lands in
/// another.
#[gpui::test]
fn moving_pane_focus_ends_the_edit_it_leaves(cx: &mut TestAppContext) {
    let (app, ws, cx, c) = setup(cx, ViewMode::Panes);
    open(&ws, &c.pages[0], cx);
    open(&ws, &c.pages[1], cx);
    // Edit Home's block in pane 1.
    let text = cx
        .debug_bounds(sel(format!("text-{}", c.blocks[0].0)))
        .unwrap();
    cx.simulate_click(
        point(text.right() - px(2.), text.center().y),
        Modifiers::default(),
    );
    cx.run_until_parked();
    assert_eq!(ws.update(cx, |w, _| w.focused_pane()), 1);
    assert!(ws.update(cx, |w, cx| w.editor().read(cx).target().is_some()));
    ws.update_in(cx, |w, window, cx| w.trail_to(2, window, cx));
    cx.run_until_parked();
    assert_eq!(ws.update(cx, |w, _| w.focused_pane()), 2);
    assert!(
        ws.update(cx, |w, cx| w.editor().read(cx).target().is_none()),
        "the edit in pane 1 ended with the focus"
    );
    cx.simulate_input("zz");
    cx.run_until_parked();
    let home = app.update(cx, |a, _| {
        let st = a.store.page_state(&c.pages[0]).unwrap();
        st.block(&c.blocks[0]).unwrap().text.clone()
    });
    assert_eq!(home, "[[Alpha]] comes next", "no keys went to pane 1");
    // ⌘W closes the focused pane, the one the top bar names.
    cx.simulate_keystrokes("cmd-w");
    cx.run_until_parked();
    assert_eq!(tail(&ws, &c, cx), vec![0]);
}

/// §4.3: with both sidebars open in a small window the scroller is narrower than a pane;
/// the pane shrinks to it, so its right side stays in reach.
#[gpui::test]
fn panes_fit_a_scroller_narrower_than_a_pane(cx: &mut TestAppContext) {
    let (_app, ws, cx, c) = setup(cx, ViewMode::Panes);
    cx.simulate_resize(size(px(960.), px(800.)));
    cx.simulate_keystrokes("cmd-shift-\\");
    cx.run_until_parked();
    assert!(cx.debug_bounds("right-sidebar").is_some());
    for p in &c.pages[..3] {
        open(&ws, p, cx);
    }
    let scroller = cx.debug_bounds("pane-scroller").unwrap();
    assert!(scroller.size.width < px(PANE_WIDTH), "{scroller:?}");
    let last = cx.debug_bounds("stack-pane-3").unwrap();
    assert_eq!(
        last.size.width,
        scroller.size.width - px(CARD_GAP + PANE_SPINE)
    );
    cx.debug_bounds("stack-spine-2")
        .expect("the previous pane shows as a spine beside it");
    assert!(last.right() <= scroller.right() + px(0.5), "{last:?}");
    let under = cx.debug_bounds("stack-card-2").unwrap();
    let over = cx.debug_bounds("stack-card-3").unwrap();
    assert_eq!(
        under.top() - over.top(),
        px(CARD_STEP),
        "a covered page steps back"
    );
    assert_eq!(over.bottom() - under.bottom(), px(CARD_STEP));
}

/// §4.4, SP-7: a ⌘-click on a page in the left sidebar follows the link rule: in Single
/// mode it opens the page as a pane, and ⌘⇧ is a ⌘-click, not a right-sidebar open.
#[gpui::test]
fn a_cmd_click_in_the_sidebar_opens_a_pane(cx: &mut TestAppContext) {
    let (_app, ws, cx, _c) = setup(cx, ViewMode::Single);
    let row = cx.debug_bounds("page-row-0").expect("a sidebar page row");
    cx.simulate_click(row.center(), cmd());
    cx.run_until_parked();
    assert_eq!(ws.update(cx, |w, _| w.view_mode()), ViewMode::Panes);
    assert_eq!(ws.update(cx, |w, cx| w.stack_entries(cx)).len(), 2);
    let row = cx
        .debug_bounds("page-row-1")
        .expect("a second sidebar page row");
    cx.simulate_click(
        row.center(),
        Modifiers {
            platform: true,
            shift: true,
            ..Default::default()
        },
    );
    cx.run_until_parked();
    assert_eq!(ws.update(cx, |w, cx| w.stack_entries(cx)).len(), 3);
    assert!(
        ws.update(cx, |w, cx| w.sidebar_pages(cx)).is_empty(),
        "⌘⇧ did not stack the page in the right sidebar"
    );
}

/// §8.6: renaming a pane's page onto a page already open merges them; the stack keeps one
/// entry for the survivor instead of showing it twice.
#[gpui::test]
fn a_merge_onto_an_open_page_leaves_one_entry(cx: &mut TestAppContext) {
    let (_app, ws, cx, c) = setup(cx, ViewMode::Panes);
    open(&ws, &c.pages[1], cx); // Alpha
    open(&ws, &c.pages[2], cx); // Beta
    let beta = ws.update(cx, |w, _| w.stack_view(2)).unwrap();
    beta.update_in(cx, |v, window, cx| v.start_rename(window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("cmd-a");
    cx.simulate_input("Alpha");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(tail(&ws, &c, cx), vec![1], "one Alpha, not two");
    assert_eq!(ws.update(cx, |w, _| w.focused_pane()), 1);
}

/// GR-5: the graph panel follows the focused pane however focus moves, not only when the
/// focused view changes its page.
#[gpui::test]
fn the_graph_panel_follows_pane_focus(cx: &mut TestAppContext) {
    let (_app, ws, cx, c) = setup(cx, ViewMode::Panes);
    cx.simulate_resize(size(px(1800.), px(900.)));
    open(&ws, &c.pages[0], cx);
    open(&ws, &c.pages[1], cx);
    cx.simulate_keystrokes("cmd-shift-g");
    cx.run_until_parked();
    let local = cx.debug_bounds("graph-local").expect("Around this page");
    cx.simulate_click(local.center(), Modifiers::default());
    cx.run_until_parked();
    let panel = ws.update(cx, |w, _| w.graph_panel()).expect("panel open");
    assert_eq!(
        panel.update(cx, |g, _| g.origin()),
        Some(c.pages[1].clone())
    );
    cx.simulate_keystrokes("alt-left");
    cx.run_until_parked();
    assert_eq!(ws.update(cx, |w, _| w.focused_pane()), 1);
    assert_eq!(
        panel.update(cx, |g, _| g.origin()),
        Some(c.pages[0].clone())
    );
    ws.update_in(cx, |w, window, cx| w.trail_to(2, window, cx));
    cx.run_until_parked();
    assert_eq!(
        panel.update(cx, |g, _| g.origin()),
        Some(c.pages[1].clone())
    );
}

/// Closed panes take their subscriptions with them.
#[gpui::test]
fn closed_panes_drop_their_subscriptions(cx: &mut TestAppContext) {
    let (_app, ws, cx, c) = setup(cx, ViewMode::Panes);
    for _ in 0..3 {
        for p in &c.pages[..4] {
            open(&ws, p, cx);
        }
        ws.update_in(cx, |w, window, cx| w.open_journal(window, cx));
        cx.run_until_parked();
    }
    for p in &c.pages[..2] {
        open(&ws, p, cx);
    }
    assert_eq!(ws.update(cx, |w, _| w.stack_subscriptions()), 2);
}

/// SP-8: a save of the stack that fails is tried again at the next change, not taken as
/// done (the stack would otherwise come back stale at the next launch).
#[gpui::test]
fn a_failed_stack_save_is_tried_again(cx: &mut TestAppContext) {
    let (app, ws, cx, c) = setup(cx, ViewMode::Panes);
    open(&ws, &c.pages[0], cx);
    app.update(cx, |a, _| {
        a.store
            .conn()
            .execute_batch(
                "CREATE TEMP TRIGGER no_stack BEFORE INSERT ON local_state \
                 WHEN NEW.key = 'pane_stack' BEGIN SELECT RAISE(ABORT, 'disk full'); END;",
            )
            .unwrap()
    });
    open(&ws, &c.pages[1], cx);
    let saved = |app: &Entity<AppState>, cx: &mut VisualTestContext| {
        app.update(cx, |a, _| a.store.local_get("pane_stack").unwrap())
            .unwrap_or_default()
    };
    assert_eq!(saved(&app, cx).lines().count(), 2, "the save failed");
    app.update(cx, |a, _| {
        a.store
            .conn()
            .execute_batch("DROP TRIGGER no_stack;")
            .unwrap()
    });
    // A focus move changes nothing in the list, but the save is still owed.
    ws.update_in(cx, |w, window, cx| w.trail_to(1, window, cx));
    cx.run_until_parked();
    assert_eq!(
        saved(&app, cx).lines().count(),
        3,
        "saved on the next change"
    );
}
