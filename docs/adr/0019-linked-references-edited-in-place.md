# 0019. Linked References are edited in place: Enter makes a child, the sidebar keeps click-to-open

Status: Accepted (2026-12-22). Decision 2 and the edited row of decision 3 are built
(#135); decision 1 and the structure keys of decision 3 are built (#136).
Source: PRD §9.2.4 (LE-1 to LE-11, AC-LE-1 to AC-LE-12), AC-1.6, FR-3.14; DESIGN.md §3.7; issues #130 to #137;
`docs/ux-research-gemini-neon.md` §5 and §7. Code it will touch:
`crates/utopia-ui/src/reference.rs` (`RefRowHost`, `reference_row`),
`crates/utopia-ui/src/page_view/` (`Item::Hit`), `crates/utopia-ui/src/workspace.rs` (the
right sidebar's host), `crates/utopia-store/src/query.rs` (`Store::ref_children`).

## Context

Most notes are written on a daily page and read again in the Linked References of a person,
a project or a date (PRD W2, W5, W7). Until now a reference row was a link: any click
outside a link opened the source page, which reset the panel's filters and its scroll
position. A to-do under "Scheduled for this day" showed no checkbox, so ticking it meant
going to its page and back. AC-1.6 said a click on a scheduled block opens its page.

The new spec gives each part of the row its own click: the bullet, the path and the group
title open the page, a link is followed, the checkbox ticks, and the rest of the text edits
the block in place. Two choices in it are not obvious and can be reversed. This record
keeps them, with the alternative for each, so the owner can change one without reopening
the others.

The panel shows a referencing block and its **direct** children only
(`Store::ref_children`), and it lists a block only while that block links to the page.
Both facts shape the choices below.

## Decision

### 1. Enter makes a child of the referencing block (LE-5)

- Enter at the end of the referencing block, or at its start, makes a new empty first
  child. No text moves.
- Enter in the middle of the referencing block moves the text after the caret into a new
  first child, so a link before the caret stays where it is.
- Enter in an inline child splits it as on a page: the new block is the next sibling
  child.
- The new block takes the caret, and the referencing block shows all its children.

Why: every block that Enter makes is under the referencing block, so the panel keeps
showing it after the next index refresh. Nothing the user types goes out of view.

**Not taken: Roam's way.** In Roam, Enter at the end of a reference makes a sibling on the
source page. The panel shows the sibling until the next refresh; then it goes, because the
sibling holds no link to the page. It matches what Enter does on a page (FR-2.2), and a
Roam user expects it. It was not taken because the line disappears while the user still
works there, and because it needs a second kind of row: a block that is in the panel only
for a while, which is local state the index does not know.

**To reverse it:** change LE-5 and AC-LE-5. Enter on the referencing block then runs the
page's own split (`outline::split_block`), and the new sibling has to be pinned in the
panel the way LE-9 pins the edited row, until the edit ends. LE-6 (arrows) must then also
step onto that pinned sibling.

### 2. The right sidebar keeps click-to-open for the text (LE-10)

- In the right sidebar's References tab, a click on a reference's text opens the source
  page with the block revealed, as before. Shift+Click stacks it in the sidebar.
- The checkbox ticks there too, as in the main column (LE-2).
- So a click on the text does a different thing in the main column (edit) and in the
  sidebar (open). This is on purpose. The pointer shows it before the click: the text
  cursor in the main column, the pointer in the sidebar (DESIGN.md §3.7).

Why: the sidebar is 380 px wide by default and shows each reference alone, with no
children. It is where a user finds a block, not where they write it. An editor there
would be cramped, and it would have no children to step into with Enter or the arrows.
The test `a_reference_row_in_the_sidebar_opens_its_block` keeps its meaning.

**Not taken: the same rule in both places.** The sidebar could edit in place as the main
column does. One rule is easier to learn, and Roam's sidebar does edit in place. It was not
taken because of the width, and because the sidebar would then need children, Enter,
arrows and the pinned row too, which doubles the work in #135 and #136 for a narrow panel.

**To reverse it:** change LE-10 and AC-LE-11, then give `Workspace` an `edit_reference`
in place of the default that opens the page. The sidebar's rows then also need inline
children and the rules of LE-5 to LE-9.

### 3. Smaller rules that follow from the preview (not expected to change)

- **No structure keys on the referencing block** (LE-7). Tab, Shift+Tab, a move, a merge
  and Delete block would move it among siblings the panel does not show, or out of the
  link. They do nothing there. The bullet opens the page, where they work.
- **Inline children stay one level deep** (LE-7). Tab would put a child two levels down,
  out of `Store::ref_children`, and Shift+Tab would put it next to the referencing block,
  out of the reference. Both do nothing. A move stays among the children.
- **The edited row stays until the edit ends** (LE-9). When the edit removes the link to
  the page, the row stays, with the editor and every keystroke, and the next refresh after
  the edit drops it. The pin is local UI state (rule 9).

## Consequences

- AC-1.6 changed: a click on a scheduled block's **bullet** opens its page; its checkbox
  and its text no longer do.
- Every write in a reference goes through the command a page uses (rule 13), so undo, the
  index and sync need nothing new. No schema change.
- A Roam user who presses Enter at the end of a reference gets a child, not a sibling.
- A click on a reference's text does different things in the main column and in the right
  sidebar. If that surprises users, revisit decision 2 first.
- Deeper children than one level are still not shown or edited in the panel. Showing them
  would need `Store::ref_children` to read a subtree and LE-7 to allow Tab.
