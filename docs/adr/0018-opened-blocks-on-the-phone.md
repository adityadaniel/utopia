# 0018. An opened block on the phone: its own draft, one compose area, and taps that links win

Status: Accepted (2026-12-08). Source: `crates/utopia-ffi/src/children.rs`,
`mobile/ios/UtopiaMobile` (`TodayScreen.swift`, `Composer.swift`, `BlockScreen.swift`,
`DayLog.swift`, `LineEditor.swift`, `Draft.swift`) (ios-prd §4.5 rule 3, §4.10–§4.12,
IO-11 to IO-13, K12–K14, C2).

## Context

The owner asked for three things in one change (ios-prd 0.5): a tap on a block opens it and
a Send there adds children to it (K12), a pull down opens Quick Find (K13), and the compose
box opens in full screen (K14). They also reported that the keyboard drops and comes back
when Return makes a new line. Before this, the phone only appended to today's note, and the
compose box lived inside the Today screen.

Four questions had no answer in the spec:

1. Where the compose box lives when a block screen is pushed, and what it writes to.
2. Whether a draft started for today follows the reader into a block.
3. How a tap on a row opens the block while a tap on a link in the same row still opens
   the link's page. SwiftUI gives a tap to a row's `onTapGesture` before a link in its
   `Text`, so with a plain tap gesture every link opened the block (seen on the simulator).
4. Why Return let the keyboard go.

## Decision

- **One compose area, under the navigation stack.** `TodayScreen` holds the stack and,
  below it, `ComposerArea`. It shows when the top of the path is Today or a block screen,
  and hides on a page screen (AC-7.4 stays). The target follows the top of the path:
  `DraftTarget.today` or `.block(pageID:blockID:)`. The area does not slide with the push,
  and its text views stay, so the keyboard does not have to come back.
- **A draft for each target.** `DraftStore` keeps `draft.json` for today, as before, and
  `draft-<block id>.json` for a block, removed when that draft is empty. `setTarget` saves
  the open draft and loads the other one. Nothing of the draft goes into the graph (C7).
- **A block's children through the core.** `Graph::append_children(block_id, lines)` uses
  the store's `append_outline_kinds` with the block as parent: one plan, one commit, one
  undo step (C2). A tombstoned or unknown block is `NotFound`; the depth limit counts from
  the block (FR-2.9). The outline shaping is shared with `append_outline`.
- **Links and to-do boxes win over the row.** A row's tap is a `simultaneousGesture`. A
  link's `OpenURLAction` and a to-do box's button claim the tap (`TapClaim`); the row
  waits 80 ms and opens the block only when nothing claimed it.
- **Return passes the caret directly.** A line that is no longer active keeps the first
  responder when another line of the same box takes it (`keepsKeyboard`), and a new line's
  text view takes the caret in `didMoveToWindow`, because a view outside a window cannot.
  The old line resigns inside the new line's `becomeFirstResponder`, so there is no moment
  with no first responder. A log of the calls showed this order for Return and for Delete
  at the start of an empty line.
- **Full screen is the same box.** `ComposeBox(expanded:)` in a `fullScreenCover`. Only
  the box whose `expanded` matches `AppModel.composerExpanded` may hold the caret.
- **Quick Find is a card over the stack**, opened by `AppModel.quickFindOpen`. Its rows are
  `FindResultsList`, which the Find sheet also uses.

## Consequences

- The 80 ms wait makes a tap that opens a block 80 ms slower than a link tap.
- A pushed page screen keeps the target of the block screen below it, but shows no box.
- A block's long text falls back to the system's one-line inline title; the full text is
  not on the block screen. The page's title is a label under the bar, because a
  `navigationSubtitle` made the pushed title inline.
- The keyboard behaviour was checked by the order of the focus calls, not by eye: the
  simulator here has no Simulator app and keeps a hardware keyboard.
