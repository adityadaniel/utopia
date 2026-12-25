# 0022. The phone edits blocks: whole-page edits, merged text, and `due::` deadlines

Status: Accepted (2026-12-25). Source: `crates/utopia-ffi/src/editor.rs`,
`crates/utopia-core/src/text.rs` (`merge`), `mobile/ios/UtopiaMobile/Redesign`
(`EditorRepository.swift`, `GraphPersistence.swift`, `GraphStore.swift`)
(PRD §2.3.7, AC-3.2, §11.1; ios-prd C1, C2, IO-9).

## Context

The owner replaced the capture-only phone app with an outliner that edits, moves and deletes
blocks. The view keeps a page as a flat list of lines with a depth. The core knows commands.
An edit can start from a list that a sync round has already changed.

The owner also decided that a date link on a to-do is its start date, and that a deadline is
a separate thing.

## Decision

- **The view sends the page before and after; the core makes the commands.** `editor_apply`
  compares the two lists and writes only the difference, so a block that another device added
  or changed stays. A block moves only when its parent changed or its order among the blocks
  that stay changed.
- **Two edits of one text are merged, not refused.** `text::merge` carries the phone's edit
  onto the current text. Where both changed the same words, both versions stay. An edit to a
  block that another device deleted brings the block back.
- **An edit the core refuses is kept.** The block moved to another page, or its page is gone:
  the reader can retry, or move the text to the draft.
- **A link makes its page when the block is left** (`editor_commit`), as on the Mac. Each
  keystroke is saved, but the block with the caret is not committed.
- **A deadline is a child block `due:: YYYY-MM-DD` of a to-do.** It needs no schema change
  and syncs like any block. The phone shows it as a flag and hides the child. The child is
  hidden only when it is a bullet with a valid ISO date and no children.
- **The core says which links are dates** (`EditorRow.days`), with the link text as it is
  written, so a schedule set on the Mac in another date form is replaced and not repeated.
- **A sync round also starts every 30 s** while the app is open and no block is being edited.

## Consequences

- The Mac shows the `due::` child as an ordinary block, and its Tasks view still reads the
  earliest date link as the due date (TK-5). The two apps disagree about "overdue" until
  TK-5 changes.
- Each reload reads every page: 0.26 s for the first read and 0.03 s after it, for 2,000
  pages of 20 blocks in a release build on a Mac. It was not measured on an iPhone.
- `docs/ios-prd.md` §4 still describes the capture-only app. The owner changes it (C8).
