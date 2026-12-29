mod linked_refs;

use gpui::{Modifiers, TestAppContext};
use linked_refs::*;
use utopia_core::BlockId;

const ABOUT: &str = " about relay quota";

impl Env<'_> {
    fn reference_rows(&mut self) -> Vec<(usize, BlockId, Vec<BlockId>)> {
        self.cx.run_until_parked();
        self.ws
            .update(self.cx, |w, cx| w.main_view().read(cx).reference_rows())
    }

    fn row_of(&mut self, hit: &BlockId) -> usize {
        self.reference_rows()
            .into_iter()
            .find(|(_, h, _)| h == hit)
            .map(|(ix, _, _)| ix)
            .unwrap_or_else(|| panic!("{hit} is not a reference row"))
    }

    fn children_shown(&mut self, hit: &BlockId) -> Vec<BlockId> {
        self.reference_rows()
            .into_iter()
            .find(|(_, h, _)| h == hit)
            .map(|(_, _, c)| c)
            .unwrap_or_default()
    }

    fn live_children(&mut self, parent: &BlockId) -> Vec<BlockId> {
        let notes = self.seeded.notes.clone();
        self.app.update(self.cx, |app, _| {
            app.store
                .page_state(&notes)
                .unwrap()
                .live_children(Some(parent))
        })
    }

    fn parent(&mut self, block: &BlockId) -> Option<BlockId> {
        let notes = self.seeded.notes.clone();
        self.app.update(self.cx, |app, _| {
            app.store.page_state(&notes).unwrap().parent_of(block)
        })
    }

    fn edit_hit_end(&mut self, hit: &BlockId) {
        self.scroll_main(-600.);
        self.scroll_main(-600.);
        let ix = self.row_of(hit);
        let (_, body) = self.find(|_| format!("hit-body-{ix}"));
        self.click_at(end_of_line(body), Modifiers::default());
        assert_eq!(self.editing().map(|e| e.1), Some(hit.clone()));
    }

    fn edit_child_end(&mut self, hit: &BlockId, child: usize) {
        self.scroll_main(-600.);
        self.scroll_main(-600.);
        let ix = self.row_of(hit);
        let (_, body) = self.find(|_| format!("hit-child-body-{ix}-{child}"));
        self.click_at(end_of_line(body), Modifiers::default());
    }

    fn editing_block(&mut self) -> Option<BlockId> {
        self.editing().map(|e| e.1)
    }

    fn plan(&mut self) -> BlockId {
        let pack = self.seeded.pack.clone();
        self.parent(&pack).expect("Pack is under the plan")
    }
}

#[gpui::test]
fn ac_le_5_enter_at_the_end_of_the_referencing_block_makes_an_empty_first_child(
    cx: &mut TestAppContext,
) {
    let mut env = setup(cx, "[[Ana]]");
    env.open_ana();
    let ask = env.seeded.ask.clone();
    let outline = env.outline();
    env.edit_hit_end(&ask);

    env.keys("enter");
    let kids = env.live_children(&ask);
    assert_eq!(
        kids.len(),
        1,
        "Enter made one child of the referencing block"
    );
    let child = kids[0].clone();
    assert_eq!(env.text(&child), "");
    assert_eq!(env.text(&ask), ASK, "no text moved");
    assert_eq!(
        env.editing().map(|e| (e.1, e.2)),
        Some((child.clone(), 0)),
        "the new child takes the caret"
    );
    assert_eq!(env.children_shown(&ask), vec![child.clone()]);

    env.undo();
    assert_eq!(env.outline(), outline, "one Cmd+Z takes the Enter back");
    assert_eq!(env.editing_block(), Some(ask.clone()), "the caret is back");

    env.keys("enter");
    env.type_text("Quota is 2 GB");
    let child = env.live_children(&ask)[0].clone();
    env.keys("escape");
    env.idle_flush();
    assert_eq!(env.text(&child), "Quota is 2 GB");
    assert_eq!(
        env.children_shown(&ask),
        vec![child],
        "after the index refresh the panel shows the new child"
    );
    assert_eq!(env.frame_queries(), 0, "no frame read reference children");
}

#[gpui::test]
fn ac_le_5_enter_after_the_link_moves_the_rest_into_a_first_child(cx: &mut TestAppContext) {
    let mut env = setup(cx, "[[Ana]]");
    env.open_ana();
    let ask = env.seeded.ask.clone();
    let outline = env.outline();
    env.edit_hit_end(&ask);
    env.keys(&vec!["left"; ABOUT.len()].join(" "));

    env.keys("enter");
    assert_eq!(env.text(&ask), "Ask [[Ana]]", "the link stays on the block");
    let kids = env.live_children(&ask);
    assert_eq!(kids.len(), 1);
    assert_eq!(env.text(&kids[0]), ABOUT, "the rest is the first child");
    assert_eq!(env.editing_block(), Some(kids[0].clone()));
    env.idle_flush();
    assert!(
        env.shown().contains(&ask),
        "the reference is still in the panel"
    );
    assert_eq!(env.children_shown(&ask), kids);

    env.undo();
    assert_eq!(env.outline(), outline, "one undo step");
    assert_eq!(env.text(&ask), ASK);
}

#[gpui::test]
fn ac_le_5_enter_at_the_start_makes_an_empty_first_child_above_the_others(cx: &mut TestAppContext) {
    let mut env = setup(cx, "[[Ana]]");
    env.open_ana();
    let plan = env.plan();
    let before = env.live_children(&plan);
    let text = env.text(&plan);
    env.edit_hit_end(&plan);
    env.keys("home");
    assert_eq!(env.editing().map(|e| e.2), Some(0));

    env.keys("enter");
    let kids = env.live_children(&plan);
    assert_eq!(kids.len(), before.len() + 1);
    assert_eq!(&kids[1..], &before[..], "the new child comes first");
    assert_eq!(env.text(&kids[0]), "");
    assert_eq!(env.text(&plan), text, "no text moved");
    assert_eq!(env.editing_block(), Some(kids[0].clone()));
    env.idle_flush();
    assert_eq!(
        env.children_shown(&plan),
        kids,
        "the block shows all its children now"
    );
}

#[gpui::test]
fn ac_le_5_enter_in_an_inline_child_makes_the_next_sibling_child(cx: &mut TestAppContext) {
    let mut env = setup(cx, "[[Ana]]");
    env.open_ana();
    let (plan, pack) = (env.plan(), env.seeded.pack.clone());
    let outline = env.outline();
    env.edit_child_end(&plan, 1);
    assert_eq!(env.editing_block(), Some(pack.clone()));

    env.keys("enter");
    let kids = env.live_children(&plan);
    let at = kids.iter().position(|k| k == &pack).unwrap();
    let new = kids[at + 1].clone();
    assert_eq!(kids.len(), 4, "one new sibling child");
    assert_eq!(env.text(&new), "");
    assert_eq!(env.text(&pack), "Pack");
    assert_eq!(env.editing_block(), Some(new.clone()));
    env.type_text("Tape");
    env.keys("escape");
    env.idle_flush();
    assert_eq!(
        env.children_shown(&plan),
        kids,
        "the panel shows every child, the new one too"
    );

    env.undo();
    env.undo();
    assert_eq!(env.outline(), outline, "typing and Enter are one step each");
}

impl Env<'_> {
    fn panel_lines(&mut self) -> Vec<BlockId> {
        self.reference_rows()
            .into_iter()
            .flat_map(|(_, hit, children)| std::iter::once(hit).chain(children))
            .collect()
    }
}

#[gpui::test]
fn ac_le_6_up_and_down_walk_the_reference_lines_and_stop_at_the_panel_edges(
    cx: &mut TestAppContext,
) {
    let mut env = setup(cx, "[[Ana]]");
    env.open_ana();
    let plan = env.plan();
    let lines = env.panel_lines();
    let at = lines.iter().position(|l| l == &plan).unwrap();
    assert_eq!(
        env.children_shown(&plan).len(),
        2,
        "the plan shows two children"
    );
    assert_eq!(lines.len(), at + 4, "the plan, two children, then one more");
    let outline = env.outline();
    env.edit_hit_end(&plan);

    for line in &lines[at + 1..] {
        env.keys("down");
        assert_eq!(env.editing_block().as_ref(), Some(line), "Down");
    }
    env.keys("down");
    assert_eq!(
        env.editing_block().as_ref(),
        lines.last(),
        "at the last reference of the panel the caret stays"
    );
    for line in lines[..lines.len() - 1].iter().rev() {
        env.keys("up");
        assert_eq!(env.editing_block().as_ref(), Some(line), "Up");
    }
    env.keys("up");
    assert_eq!(
        env.editing_block().as_ref(),
        lines.first(),
        "at the first reference the caret stays"
    );
    assert_eq!(env.outline(), outline, "the arrows write nothing");
    assert_eq!(env.main_page(), Some(env.seeded.ana.clone()));

    let ask = env.seeded.ask.clone();
    let ix = env.row_of(&ask);
    let (_, body) = env.find(|_| format!("hit-body-{ix}"));
    env.click_at(end_of_line(body), Modifiers::default());
    assert_eq!(
        env.editing_block(),
        Some(ask),
        "a click on another reference's text moves the edit there"
    );
    assert_eq!(env.frame_queries(), 0);
}

impl Env<'_> {
    fn undo_depth(&mut self) -> usize {
        self.app.update(self.cx, |app, _| app.store.undo_depth())
    }

    fn deleted(&mut self, block: &BlockId) -> bool {
        let notes = self.seeded.notes.clone();
        self.app.update(self.cx, |app, _| {
            let st = app.store.page_state(&notes).unwrap();
            st.block(block).is_some_and(|b| b.deleted_at.is_some()) && !st.is_live(block)
        })
    }

    fn writes_nothing(&mut self, keys: &str, on: &BlockId) {
        let (outline, depth) = (self.outline(), self.undo_depth());
        self.keys(keys);
        assert_eq!(self.outline(), outline, "{keys} wrote no structure");
        assert_eq!(self.undo_depth(), depth, "{keys} added no undo step");
        assert_eq!(
            self.editing_block().as_ref(),
            Some(on),
            "{keys}: the edit stays"
        );
    }
}

#[gpui::test]
fn ac_le_7_structure_keys_stay_inside_the_preview(cx: &mut TestAppContext) {
    let mut env = setup(cx, "[[Ana]]");
    env.open_ana();
    let plan = env.plan();
    let kids = env.live_children(&plan);
    let (van, pack) = (kids[0].clone(), kids[1].clone());
    let text = env.text(&plan);
    env.edit_hit_end(&plan);

    for keys in [
        "tab",
        "shift-tab",
        "cmd-shift-up",
        "cmd-shift-down",
        "cmd-enter",
        "cmd-shift-backspace",
        "home backspace",
    ] {
        env.writes_nothing(keys, &plan);
    }
    assert_eq!(env.text(&plan), text);

    env.edit_child_end(&plan, 0);
    assert_eq!(env.editing_block(), Some(van.clone()));
    for keys in ["tab", "shift-tab", "cmd-shift-up"] {
        env.writes_nothing(keys, &van);
    }

    let depth = env.undo_depth();
    env.keys("cmd-shift-down");
    assert_eq!(&env.live_children(&plan)[..2], &[pack.clone(), van.clone()]);
    assert_eq!(env.undo_depth(), depth + 1, "the swap is one undo step");
    assert_eq!(
        env.editing_block(),
        Some(van.clone()),
        "the caret moves with it"
    );
    assert_eq!(env.children_shown(&plan), env.live_children(&plan));

    env.keys("cmd-enter");
    let above = env.live_children(&plan)[1].clone();
    assert_eq!(env.parent(&above), Some(plan.clone()));
    assert_eq!(env.live_children(&plan)[2], van, "a sibling child above");
    assert_eq!(env.editing_block(), Some(above.clone()));

    env.keys("cmd-shift-backspace");
    assert!(env.deleted(&above), "Delete block leaves a tombstone");
    assert_eq!(
        env.editing().map(|e| (e.1, e.2)),
        Some((pack.clone(), "Pack".len())),
        "the caret goes to the end of the line above"
    );
    env.keys("escape");
    env.idle_flush();
    assert_eq!(env.children_shown(&plan), env.live_children(&plan));
    assert_eq!(env.frame_queries(), 0);
}

#[gpui::test]
fn ac_le_8_backspace_in_an_empty_child_tombstones_it(cx: &mut TestAppContext) {
    let mut env = setup(cx, "[[Ana]]");
    env.open_ana();
    let (plan, pack) = (env.plan(), env.seeded.pack.clone());
    env.edit_child_end(&plan, 1);
    env.keys("enter");
    let empty = env.editing_block().unwrap();
    assert_eq!(env.parent(&empty), Some(plan.clone()));
    let (outline, depth) = (env.outline(), env.undo_depth());

    env.keys("backspace");
    assert!(env.deleted(&empty), "a tombstone, the id is kept");
    assert_eq!(
        env.editing().map(|e| (e.1, e.2)),
        Some((pack.clone(), "Pack".len())),
        "the caret is at the end of the line above"
    );
    assert_eq!(env.undo_depth(), depth + 1, "one undo step");
    assert!(!env.children_shown(&plan).contains(&empty));

    env.undo();
    assert_eq!(env.outline(), outline, "Cmd+Z brings the child back");
}

#[gpui::test]
fn enter_on_an_empty_inline_child_makes_a_sibling_child(cx: &mut TestAppContext) {
    let mut env = setup(cx, "[[Ana]]");
    env.open_ana();
    let (plan, pack) = (env.plan(), env.seeded.pack.clone());
    env.edit_child_end(&plan, 1);
    env.keys("enter");
    let empty = env.editing_block().unwrap();
    assert_ne!(empty, pack);
    assert_eq!(env.parent(&empty), Some(plan.clone()));
    env.keys("enter");
    let next = env.editing_block().unwrap();
    assert_ne!(next, empty);
    assert_eq!(env.parent(&next), Some(plan.clone()));
    assert_eq!(env.text(&next), "");
    let kids = env.live_children(&plan);
    let at = kids.iter().position(|k| k == &empty).unwrap();
    assert_eq!(kids[at + 1], next);
}

#[gpui::test]
fn ac_le_7_backspace_at_the_start_of_a_child_merges_it_into_the_line_above(
    cx: &mut TestAppContext,
) {
    let mut env = setup(cx, "[[Ana]]");
    env.open_ana();
    let (plan, pack) = (env.plan(), env.seeded.pack.clone());
    let kids = env.live_children(&plan);
    let van = kids[0].clone();
    let text = env.text(&plan);

    env.edit_child_end(&plan, 1);
    env.keys("home backspace");
    assert!(env.deleted(&pack));
    assert_eq!(
        env.text(&van),
        "Book the vanPack",
        "into the previous child"
    );
    assert_eq!(
        env.editing().map(|e| (e.1, e.2)),
        Some((van.clone(), "Book the van".len()))
    );

    env.keys("home backspace");
    assert!(
        !env.deleted(&van),
        "the first Backspace turns the to-do into a bullet"
    );
    env.keys("backspace");
    assert!(env.deleted(&van));
    assert_eq!(
        env.text(&plan),
        format!("{text}Book the vanPack"),
        "the first child merges into the referencing block"
    );
    assert_eq!(
        env.editing().map(|e| (e.1, e.2)),
        Some((plan.clone(), text.len()))
    );
    assert_eq!(env.children_shown(&plan), env.live_children(&plan));
}
