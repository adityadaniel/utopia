# UX Research: Desktop App Improvement Goal

## 1. Summary

**Goal:** Make **Linked References** live and editable in place — rendering real block kinds (including interactive to-do checkboxes and done strikethrough) and allowing direct in-place text/child editing on the referencing block without navigating away from the current page or Daily Notes feed.

**Why this beats every other candidate:** Utopia is built on Roam's unifying mental model (`PRD.md §0`, `§2.3`): notes live nowhere and everywhere, most capture lands in Daily Notes, and concept, project, person, and future-date pages assemble their living content in **Linked References** (`PRD.md §4.3` W2, W5, W7). Today, Linked References are strictly read-only, render every referencing block and inline child as a plain bullet (`•`) — hiding even to-do checkboxes and completion state on "Scheduled for this day" items — and kick the user off the page on every click. Unlike the other strong candidates (which either have working fallbacks like global search / stacked panes, or trigger rarely like page deletion), read-only Linked References tax almost every daily session and break the core Roam promise of working *through* backlinks without losing context. Moreover, `PageView` already hosts `BlockEditor` on foreign-page blocks for expanded `((block-ref))` / `{{embed}}` transclusions, `TasksView` already toggles foreign-page to-dos through the canonical command path, and `Store::linked_references` already joins the `block` table — so the architecture is already primed for it.

---

## 2. Candidates considered

1. **In-page Find (`Cmd+F`):** `Cmd+F` is completely unbound in `crates/utopia-ui/src/actions.rs` (only global `FullSearch` on `cmd-shift-f` at `actions.rs:253` and `EmacsForwardChar` on `ctrl-f` at `actions.rs:708` exist), even though `crates/utopia-ui/src/theme.rs:442` already documents `highlight_bg` as *"A search hit or a find-in-page highlight"*. **Why it lost:** Global `Cmd+Shift+F` (`crates/utopia-ui/src/quick_jump.rs:344-403`) already provides fast FTS5 search with scope/age filters and a preview pane, so users have a working keyboard search path; Linked References have no in-place workaround at all.
2. **Reference Hover Peek Cards & Link Hover States (`PRD.md` FR-4.8, AC-3.3, `DESIGN.md §3.1`, `§6.2`):** `LinkText` (`crates/utopia-ui/src/rich.rs:510-620`) only sets `CursorStyle::PointingHand` on link hitboxes — there is no hover underline, no alias tooltip, and no hover peek card showing target title, first 3 blocks, and backlink count (even though `GraphView` already builds a hover card at `crates/utopia-ui/src/graph_view.rs:48-53`). **Why it lost:** Stacked panes (`Cmd+Click` peek in Single mode, `PRD.md` SP-6, `crates/utopia-ui/src/pane_stack.rs:185`) and Shift-click into the right sidebar already let users inspect a linked page beside their note without losing place.
3. **Multi-block Structural Operations on Block Selection (`PRD.md` FR-2.21):** `crates/utopia-ui/src/page_view/block_selection.rs:310-338` only binds `Copy`, `Cut`, `Backspace`, `Delete`, `Escape`, `SelectUp`, `SelectDown`, and `SelectAll` under `BLOCK_SELECTION_CONTEXT`, while `Indent`, `Outdent`, `MoveBlockUp`, `MoveBlockDown`, `ToggleTodo`, and `DeleteBlock` are bound only to `EDITOR` (`crates/utopia-ui/src/actions.rs:302-365`), so selecting multiple sibling blocks and pressing `Tab`, `Shift+Tab`, `Cmd+Shift+↑/↓`, or `Alt+Enter` does nothing. **Why it lost:** Subtree moves and indents already work from a parent block (FR-2.4, FR-2.6), and bulk sibling re-indenting happens far less often than reviewing and acting on Linked References across Daily Notes, people, and project pages.
4. **Trash & Recovery View + Safe Page Deletion (`PRD.md` AC-1.5, `§2.3.7`):** `⋯ → Delete page` (`crates/utopia-ui/src/workspace.rs:4822-4829`, `crates/utopia-ui/src/page_view.rs:3455`) immediately tombstones a page with no confirmation; `"Restore from trash"` (`page_view.rs:4695`) only shows while that deleted page stays open; and `Store::list_trash()` / `Store::empty_trash()` (`crates/utopia-store/src/pages.rs:1006-1046`) have zero callers in `crates/utopia-ui/src/`, leaving deleted pages (including deleted daily pages once revisited per AC-1.5) unreachable in the UI after navigating away or restarting. **Why it lost:** Severe trust gap when triggered, but page deletion is a rare event compared with the daily, session-wide friction of read-only Linked References.
5. **Keyboard Focus Rings, Floating Menu Dismissal & Slash Menu Scrolling (`DESIGN.md §5`, `§3.14`, `§6.1`, `§6.2`):** `FOCUS_RING` (`crates/utopia-ui/src/theme.rs:306-307`) is unused anywhere; reference Date/Sort menus (`crates/utopia-ui/src/page_view.rs:5141-5252`), the sync popover (`crates/utopia-ui/src/workspace.rs:3515-3555`), and search's age menu (`crates/utopia-ui/src/quick_jump.rs:855-885`) do not close on outside click or Escape (`workspace.rs:505` only checks `block_menu` and `page_menu`); and `render_autocomplete` (`crates/utopia-ui/src/editor.rs:2403-2472`) renders 14+ slash commands plus templates and plugins with no `max_h`, no scroll container, and no hover fill, clipping off-screen near the bottom of the window. **Why it lost:** Important polish and accessibility hygiene (much of it already cataloged in `DESIGN.md §6.2`), whereas live, editable Linked References unlocks a core daily workflow of the product.

---

## 3. Evidence

### 3.1 The store discards block kind and to-do state when querying Linked References

- **`crates/utopia-store/src/query.rs:39-63`** (`HitRow` and `hit_row`): only reads `src_block_id`, `src_page_id`, `anchor_start`, `anchor_end`, `text`, `updated_at`, `parent_id`, `position`.
- **`crates/utopia-store/src/query.rs:128-139`** (`RefHit`): carries `block`, `page`, `text`, `breadcrumb`, `anchors`, `updated_at`, `order` — **no `kind: BlockKind` and no `checked: bool`**.
- **`crates/utopia-store/src/query.rs:1095-1110`** (`Store::linked_references`) and **`crates/utopia-store/src/query.rs:1349-1366`** (`Store::block_backlinks`): the SQL already performs `FROM ref r JOIN block b ON b.id=r.src_block_id`, where `b.block_type`, `b.heading_level`, and `b.checked` are columns on `block` (`PRD.md §10.2`), yet those columns are omitted from the `SELECT` list.
- **`crates/utopia-store/src/query.rs:163-167`** (`RefChildren`) and **`crates/utopia-store/src/query.rs:1199-1237`** (`Store::ref_children`): inline children are returned as `Vec<(BlockId, String)>` from `SELECT id, text FROM block WHERE parent_id=?1 ...`, also dropping `block_type`, `heading_level`, and `checked`. By contrast, `Store::block_preview` in the very same file (`crates/utopia-store/src/query.rs:973-996`) already selects `id, text, block_type, heading_level, checked` for search previews.

### 3.2 Linked References draw every block as a plain read-only bullet and force navigation on click

- **`crates/utopia-ui/src/reference.rs:51-89`** (`RefRowHost` trait): exposes only `open_reference`, `open_reference_page`, `follow_reference`, and `expand_reference_children`. There are no methods to edit a reference block or toggle a to-do checkbox in place.
- **`crates/utopia-ui/src/reference.rs:137`** and **`250-292`** (`reference_row`):
  - Line `137`: `let bullet = || div().w(px(14.)).text_color(th.bullet).child("•");` hardcodes a literal bullet character (`•`, which also diverges from `DESIGN.md §2.5`/`§3.1` for to-do checkboxes and headings) for every referencing block (line `265`) and every inline child (line `210`).
  - As a result, a to-do such as `☐ Pay rent [[December 1st, 2026]]` scheduled for today (`PRD.md` FR-1.12, W5) renders in Daily Notes' "Scheduled for this day" panel as `• Pay rent December 1st, 2026` — indistinguishable from an ordinary note, with neither a checkbox nor done strikethrough.
  - Lines `277-291`: any left mouse-down on the row outside a link calls `this.open_reference(page.clone(), block.clone(), e.modifiers.shift, window, cx)`.
- **`crates/utopia-ui/src/page_view.rs:825-836`** (`impl RefRowHost for PageView::open_reference`): ends any active edit and emits `PageViewEvent::Open`, navigating the pane away from the current page (or in the Daily Notes feed, opening the source page as a new pane/view and leaving the feed).
- **`crates/utopia-ui/src/page_view.rs:5869-5904`** (`Item::Hit` rendering) and **`crates/utopia-ui/src/page_view.rs:2165-2185`** (Daily Notes feed's `"Scheduled for this day"` Linked References): both render `Item::Hit` exclusively through read-only `reference::reference_row`.

### 3.3 `PageView` already has the infrastructure for foreign-page editing and toggling — just not on `Item::Hit`

- **Foreign-page editing already works for embeds:** `push_with_embeds` (`crates/utopia-ui/src/page_view.rs:6455-6508`) emits `Item::Row(RowItem { page: row.page_id, block: id, embed: embed + 1, ... })` for blocks belonging to *other* pages; `rich_element` (`page_view.rs:3654-3685`) translates clicks via `rendered.source_offset(i)` and calls `self.edit(r.page.clone(), r.block.clone(), Some(caret), ...)`, hosting the shared `BlockEditor` in place (`page_view.rs:3730`).
- **Foreign-page to-do toggling already works in Tasks:** `TasksView::toggle` (`crates/utopia-ui/src/tasks_view.rs:186-209`) ticks to-dos on any page via `app.store.set_block_kind(&page, &block, BlockKind::Todo, checked)` followed by `app.changed(vec![page], true, cx)`.
- **Why `Item::Hit` currently cannot host `BlockEditor`:**
  - `PageView::row_index` (`crates/utopia-ui/src/page_view.rs:1774-1778`) only checks `Item::Row`, ignoring `Item::Hit`.
  - `PageView::splice_items` (`crates/utopia-ui/src/page_view.rs:1813-1841`) only attaches the editor's `FocusHandle` to `Item::Row` and `Item::Header`, so an editor inside `Item::Hit` would lose keystrokes if scrolled out of view.
  - `PageView::interest_after_build` (`crates/utopia-ui/src/page_view.rs:1194-1204`) only sets `Interest::AllPages` for `Item::QueryHeader` and `open_embeds`, not when an `Item::Hit` is being edited.

### 3.4 Related spec references & tensions

- **`PRD.md §0` & `§2.3`**: *"Notes live nowhere and everywhere"*; *"The block is the atom."*
- **`PRD.md §4.3` (W2 Lateral retrieval, W5 Future task surfacing, W7 People CRM)**: the core daily workflows where users live inside Linked References on concept, date, and person pages.
- **`PRD.md` FR-1.10, FR-1.12**: future dates receive scheduled blocks under **"Scheduled for this day"** in Linked References.
- **`PRD.md` FR-2.13**: `todo` checkboxes are first-class block types.
- **`PRD.md` FR-3.1, FR-3.4, FR-4.4**: Linked References live-update while editing; transcluded blocks edit the original block in place.
- **`DESIGN.md §3.1`, `§3.7`**: checkboxes (16 px, `--link` fill, `--paper` check, `--muted` strikethrough on done) and Linked References panel styling (`--well`, `REFERENCE` 14/26, bold `--ink` self-references, inline children with thread lines).
- **Spec note (`PRD.md` AC-1.6 & `crates/utopia-ui/tests/workspace.rs:945`):** `PRD.md` AC-1.6 states that clicking a scheduled block navigates to the source page, and `workspace.rs:945` asserts that clicking `ref-block-0` in the right sidebar navigates to the source page and unfolds its parent. Section 5 preserves navigation on the group title, breadcrumb, bullet, and right-sidebar body text while making main-pane Linked Reference checkboxes interactive and text editable in place; AC-1.6 and `DESIGN.md §3.7` should be updated alongside the implementation to document the split click targets (bullet/header/breadcrumb → navigate, checkbox → toggle, body text → edit in place).

---

## 4. Affected user journeys

### Journey 1: Morning triage of "Scheduled for this day" on Today's Daily Note (`PRD.md` W5, FR-1.12)
1. Last week on November 2nd, the user wrote two tasks on a project page: `☐ Pay rent [[December 1st, 2026]]` and `☐ Send beta deck to [[Ana]] [[December 1st, 2026]]`.
2. On December 1st, the user launches Utopia into the Daily Notes feed and expands today's **Linked references · Scheduled for this day** panel (`page_view.rs:2165-2185`).
3. **Friction today:** Both tasks render as plain bullets (`• Pay rent December 1st, 2026`) with no checkboxes (`reference.rs:137`). The user cannot tell whether either task is open or done. When they click "Pay rent" to check it off, `reference.rs:288` kicks them out of Today's Daily Note and navigates to November 2nd. They press `Alt+Enter` to tick it, click Back to return to Daily Notes, lose their scroll position, and repeat the round-trip for every scheduled task.
4. **With this change:** Each scheduled to-do displays its real 16 px checkbox right inside Today's Linked References. One click ticks it off (strikethrough + muted text immediately, synced, undoable with `Cmd+Z`, sidebar Tasks count decrements), and clicking the text lets the user reschedule (`[[December 3rd, 2026]]`) or add a note without ever leaving today's feed.

### Journey 2: Reviewing a Person or Project page during a meeting (`PRD.md` W2, W7)
1. Before a 1:1, the user opens `[[Ana]]` via `Cmd+K`. Most of their history with Ana was captured on Daily Notes, so it lives in **Linked references** (30+ entries, filtered by co-reference chip `[[Atlas Launch]]` and date filter "Last 30 days").
2. During the meeting, Ana resolves an open question mentioned in last Tuesday's daily note (`• Ask [[Ana]] about relay quota` with two child bullets).
3. **Friction today:** The user wants to add a quick resolution note under that bullet or mark a child to-do done. Clicking the bullet navigates away from `[[Ana]]` to last Tuesday's page (`page_view.rs:826-836`), destroying their active Linked References filters (`controls_open`, `query.also`, `query.since`) and scroll position (`page_view.rs:1417-1435` calls `reset_page_ui` on page change).
4. **With this change:** The user clicks directly into the reference text (or one of its inline children) on `[[Ana]]`, edits or adds a child bullet in place, ticks off the child to-do, and presses `Escape` — keeping `[[Ana]]`, their active filters, and all other backlinks in view.

### Journey 3: Synthesizing notes on a Concept page (`PRD.md` W2, FR-3.10)
1. A researcher opens `[[Mindfulness]]`, filters Linked References to `Also mentions: [[Books]]`, and scans 12 matching excerpts across 6 pages.
2. They spot a broken link (`[[Atention]]`), an un-tagged concept, or a missing clarifying detail in one of the excerpts.
3. **Friction today:** Fixing three small typos across three linked references requires six navigations (open source → edit → Back → re-open Filter → re-apply `[[Books]]` chip → scroll back down, ×3).
4. **With this change:** They click straight into each excerpt's text, fix the typo or add `[[Attention]]` with full `[[` autocomplete, press `Escape`, and keep reading down the filtered panel. Clicking a block's bullet, breadcrumb part, or source page header still jumps directly to the source page whenever full surrounding context is needed.

---

## 5. Proposed change

### 5.1 Store layer (`crates/utopia-store/src/query.rs`) — no schema migration

Respecting **AGENTS.md rules 2, 3, and 14** (CRDT is source of truth, projections are read at index time, no schema bump needed because `block.block_type`, `block.heading_level`, and `block.checked` already exist in v11):

- Add a `RefChild` struct (replacing `(BlockId, String)` in `RefChildren` at `query.rs:163-167`):
  ```rust
  #[derive(Debug, Clone, PartialEq, Eq)]
  pub struct RefChild {
      pub block: BlockId,
      pub text: String,
      pub kind: BlockKind,
      pub checked: bool,
  }
  ```
- Extend `HitRow` (`query.rs:39-63`) and `RefHit` (`query.rs:128-139`) with `pub kind: BlockKind` and `pub checked: bool`.
- Update the existing `SELECT` statements in `Store::linked_references` (`query.rs:1098-1104`), `Store::block_backlinks` (`query.rs:1353-1359`), and `Store::ref_children` (`query.rs:1209-1212`) to include `b.block_type, b.heading_level, b.checked` and decode them with the existing block-kind decoder already used by `Store::block_preview` (`query.rs:973`).
- Keep `hits_from` (`query.rs:1057-1092`) populating `kind` and `checked` on `RefHit`. Zero extra SQL queries are added.

### 5.2 Shared reference row component (`crates/utopia-ui/src/reference.rs`)

- Extend `RefRowHost` (`reference.rs:51-89`) with two methods (with safe defaults so non-editing hosts stay minimal):
  - `fn toggle_reference_todo(&mut self, page: PageId, block: BlockId, checked: bool, cx: &mut Context<Self>);`
  - `fn edit_reference(&mut self, page: PageId, block: BlockId, caret: usize, window: &mut Window, cx: &mut Context<Self>)` — default implementation falls back to `self.open_reference(page, block, false, window, cx)`, preserving click-to-navigate in the narrow right sidebar (`Workspace`, `workspace.rs:355-391`) and keeping `workspace.rs:945` green.
- Pass an optional `editor: Option<&Entity<BlockEditor>>` and `host_id: EntityId` inside `RefRow` (or a small `RefEdit` context struct) so `reference_row` can tell whether `hit.block` or any `child.block` is currently being edited in this host.
- **Markers & Block Kinds** (replacing hardcoded `"•"` at `reference.rs:137`):
  - **Bullet / navigation handle:** clicking the bullet (14 px slot, `--bullet`, cursor pointer, tooltip `"Open in source page"`) calls `open_reference(page, block, e.modifiers.shift, window, cx)`. (The breadcrumb parts and group title continue calling `open_reference_page` as today.)
  - **`BlockKind::Todo`:** render the exact 16 px checkbox of `DESIGN.md §3.1` beside the bullet (matching `page_view.rs:3933` and `tasks_view.rs:380`):
    - Tokens: `TODO_SIZE` (16), `TODO_GAP` (4), `TODO_CHECK_SIZE` (11), `RADIUS_CHIP` (4), border `th.line_strong` (rest) or `th.link` (done), fill `th.link` when done, `Icon::Check` in `th.paper` (`DESIGN.md §2.1` "On a fill").
    - Done to-do text: `th.muted` with `StrikethroughStyle` (applied to `StyledText` runs when `!editing`).
    - Clicking the checkbox stops propagation and calls `host.toggle_reference_todo(page, block, !checked, cx)`.
  - **`BlockKind::Heading(1..=3)` / `BlockKind::Quote` / `BlockKind::Code`:** style the reference text respectfully within the compact `REFERENCE` scale (bold `th.ink` for headings, 2 px left bar + italic `th.ink_3` for quotes, `th.code_bg` fill + `code_mono()` for code — using existing `theme.rs` tokens without inflating the panel).
- **In-place Editing (`PageView` host):**
  - When `editor.is_editing(host_id, &hit.page, &hit.block)` (or for a child, `editor.is_editing(host_id, &hit.page, &child.block)`), render `editor.clone()` inside a wrapper styled with `REFERENCE` (`14 / 26`), `bg(th.paper)`, `rounded(px(RADIUS_CONTROL))`, `px_1()`, and a `1.5 px` border in `th.link` (the same inset edit ring used by `render_property_edit` in `DESIGN.md §3.8`, clearly signaling live edit mode inside the `--well` panel).
  - When not editing, clicking a link (`rendered.link_at(i)`) still calls `follow_reference` (unchanged); clicking non-link text in an editable host computes `caret = rendered.source_offset(i)` (exact same translation as `page_view.rs:3674`) and calls `host.edit_reference(page, block, caret, window, cx)` (while `Shift+Click` on the row still opens the source page in the right sidebar, honoring `PRD.md` W6 / RS-5).

### 5.3 PageView editing lifecycle & virtualization (`crates/utopia-ui/src/page_view.rs`)

- **Data model on `PageView`:**
  - Change `Item::Hit.children` (`page_view.rs:176`) from `Vec<(BlockId, String)>` to `Vec<RefChild>`.
  - Add `pinned_hit: Option<(PageId, BlockId)>` (local UI state, rule 9): while the user is editing a `Hit` block, pin that `(page, block)` in the view's current `Item::Hit` until blur, so if the user temporarily deletes or retypes `[[CurrentPage]]` mid-edit, the block is never yanked out from under the caret on a 250 ms debounced `IndexUpdated` flush. Once editing ends (`Blurred`), clear `pinned_hit` and let the next index refresh remove it naturally if the link is genuinely gone.
- **`RefRowHost` implementation (`page_view.rs:825-871`):**
  - `toggle_reference_todo`: call `app.store.set_block_kind(&page, &block, BlockKind::Todo, checked)` and `app.changed(vec![page], true, cx)` (identical to `TasksView::toggle` at `tasks_view.rs:201-208`, obeying rules 1, 2, 13: one CRDT command, one undo step, synced). Invalidate `refs_key` / `ref_children_cache` and rebuild.
  - `edit_reference`: set `self.pinned_hit = Some((page.clone(), block.clone()))`, call `self.editor.update(cx, |e, cx| e.vim_click_entry(cx))`, and enter `self.edit(page, block, Some(caret), None, window, cx)`.
- **Focus & virtualization invariants (`page_view.rs:1630-1845`):**
  - Add `hit_index(&self, block: &BlockId) -> Option<usize>` that finds the `Item::Hit` where `hit.block == *block || children.iter().any(|c| c.block == *block)`.
  - Update `PageView::edit` (`page_view.rs:1630-1730`) to check `self.row_index(&block).or_else(|| self.hit_index(&block))` so editing a reference block reveals its `Item::Hit` in `self.list` (including `leave_room_for_the_pinned_day` in the Daily Notes feed!) instead of calling `e.end(cx)`.
  - Update `PageView::splice_items` (`page_view.rs:1813-1841`) so an `Item::Hit` whose `hit.block` or any `child.block` is currently being edited by `host` receives `Some(handle.clone())` in `ListState::splice_focusable`. This upholds the AGENTS.md rule that a scrolled-off focused editor stays rendered and never drops shortcuts.
  - Update `PageView::interest_after_build` (`page_view.rs:1194-1204`) to return `Interest::AllPages` whenever `self.pinned_hit.is_some()` (or whenever any `Item::Hit` is shown and an edit targets a foreign page), so edits to foreign reference blocks immediately refresh the `Item::Hit` and its inline children without waiting for a full page reload.
- **Editor events inside `Item::Hit` (`page_view.rs:2491-2940`):**
  - Typing, IME composition, `Bold`/`Italic`/`Code`, `ToggleTodo` (`Alt+Enter`), `[[`/`#`/`((`/`/` autocomplete, `Undo`/`Redo`, and Vim motions work automatically because `BlockEditor` already mutates `(t.page, t.block)` through `AppState`.
  - **`EditorEvent::Split` (`Enter`):**
    - If editing `hit.block` at the end of the line (or with children), insert a new child block under `hit.block` in `t.page` (auto-adding `hit.block` to `self.expanded_children` so the new child is immediately visible below the hit) rather than inserting a sibling on `t.page` that lacks `[[CurrentPage]]` and would vanish from Linked References.
    - If editing a `RefChild`, run normal `outline::split_block` in `t.page` (creating a sibling child under `hit.block`, which stays visible inside the same `Item::Hit`) and focus the new child block.
  - **`EditorEvent::Navigate` (`Up`/`Down`):** step cleanly between `hit.block` and its visible `children` inside the same `Item::Hit` (using `Goal::FirstLine(x)` / `Goal::LastLine(x)`).
  - **`EditorEvent::Indent` / `Outdent` / `MoveBlock` / `MergeBackward` / `DeleteBlock`:**
    - Allowed on `RefChild` blocks (within `hit.block`'s subtree on `t.page`, never outdenting above `hit.block` so a child doesn't silently disappear from the panel).
    - On `hit.block` itself, `Indent`/`Outdent`/`MergeBackward` are no-ops inside the reference panel (the user can click the bullet to open full source context if they want to restructure `hit.block` relative to unseen siblings on `t.page`).
  - **`EditorEvent::Blurred`:** clear `self.pinned_hit`, re-splice `self.list`, and invalidate `refs` if the block was edited so backlink membership stays exact.

### 5.4 Right Sidebar (`crates/utopia-ui/src/workspace.rs`)

- Implement `toggle_reference_todo` on `impl RefRowHost for Workspace` (`workspace.rs:355-391`) using the exact same `app.store.set_block_kind(&page, &block, BlockKind::Todo, checked)` + `app.changed(vec![page], true, cx)` path, so users can also tick to-dos directly from the right sidebar's References tab (`workspace.rs:3791`).
- Keep `edit_reference` on `Workspace` using the default `open_reference` fallback (navigation-first in the compact 380 px inspector), keeping right-sidebar behavior crisp and preserving existing test `workspace.rs:945`.

### 5.5 Theme tokens used (`crates/utopia-ui/src/theme.rs`)

No new raw colors, sizes, or radii are introduced (`DESIGN.md §2`). All styling uses existing tokens:
- Surface & borders: `th.well` (panel), `th.paper` (in-place editor fill & check glyph on `--link`), `th.hover` (row hover), `th.line` (thread line), `th.line_strong` (unchecked checkbox border), `th.link` (checked checkbox fill/border & active in-place editor ring).
- Text & states: `th.ink`, `th.ink_2`, `th.ink_3`, `th.muted` (done to-do text & breadcrumbs), `th.bullet` (bullet navigation handle), `th.code_bg` (code reference blocks).
- Type roles & dimensions: `REFERENCE` (14 / 26), `CAPTION_SIZE` (12), `TODO_SIZE` (16), `TODO_GAP` (4), `TODO_CHECK_SIZE` (11), `RADIUS_CHIP` (4), `RADIUS_CONTROL` (6).
- Contrast: every pair (`th.paper` on `th.link`, `th.muted` on `th.well`, `th.ink` on `th.paper`) is already verified ≥ 4.5:1 in both light and dark themes by `theme::tests::every_text_pair_reaches_contrast`.

---

## 6. Acceptance criteria

1. **Store projection carries kind and checked state (`crates/utopia-store/src/query.rs` unit tests):**
   - `Store::linked_references`, `Store::block_backlinks`, and `Store::ref_children` return the exact `BlockKind` (`Bullet`, `Todo`, `Heading(1..=3)`, `Quote`, `Code`, `Numbered`) and `checked` boolean for both referencing blocks and their inline children, and stay identical after `doctor --rebuild` (rule 2).
2. **To-do rendering & in-place ticking in Linked References (`crates/utopia-ui/tests/workspace.rs` & `layout.rs`):**
   - On a daily page (both in the Daily Notes feed under `"Scheduled for this day"` and on the day's own page) and on a normal page, a `BlockKind::Todo` in Linked References renders a 16×16 checkbox (`debug_selector` e.g. `hit-todo-<ix>`) and, when checked, draws done styling (`th.muted` + strikethrough).
   - Clicking the checkbox toggles `checked` in the source page's CRDT shard in one undo step (`Cmd+Z` reverts it), updates the sidebar's open Tasks count (`tasks-nav-count`), and does **not** navigate away from the current page or reset active Linked References filters.
   - Ticking a to-do inside the right sidebar's Incoming References tab also toggles the source block without navigating away.
3. **In-place text editing in Linked References (`crates/utopia-ui/tests/workspace.rs`):**
   - Clicking the body text of an `Item::Hit` on a page view or in the Daily Notes feed opens `BlockEditor` in place on the source `(page, block)` with the caret at the clicked offset (`Rendered::source_offset`), without changing `ws.main_page(cx)` or clearing `controls_open` / `query.also` / `query.since`.
   - Typing text and pressing `Escape` commits the change to the source page (verified in `Store::page_state(&source)`), leaves the user on the current page, and is reversible with `Cmd+Z`.
   - Editing an inline child (`RefChild`) inside an `Item::Hit` updates that child block on the source page in place; pressing `Enter` creates a new visible child under the referencing block and focuses it.
   - Deleting `[[CurrentPage]]` mid-edit inside a Linked Reference does **not** close the editor or drop keystrokes on the 250 ms idle flush; the hit is removed only after blur/commit.
4. **Navigation targets preserved (`crates/utopia-ui/tests/workspace.rs`):**
   - Clicking a Linked Reference's **bullet**, **breadcrumb part**, or **group title** still navigates to the source page/block (unfolding collapsed ancestors, as in `workspace.rs:945`), and `Shift+Click` opens the source page in the right sidebar.
   - Clicking a `[[page]]`, `#tag`, or `((block))` link inside a Linked Reference still follows that link.
   - Clicking `ref-block-0` text in the right sidebar continues to navigate to the source page (`workspace.rs:945` stays green).
5. **Virtualization & focus safety (`crates/utopia-ui/tests/layout.rs` & `workspace.rs`):**
   - While editing an `Item::Hit`, scrolling the `PageView` list so the `Item::Hit` leaves the viewport keeps `BlockEditor` rendered via `ListState::splice_focusable`, and global/editor shortcuts (`Escape`, `Cmd+Z`, `Cmd+K`) continue to fire.
   - `PageView::ref_children_frame_queries()` remains `0` during render frames (no blocking store reads in `render`, rule 10).
6. **Visual verification (`UTOPIA_SHOT_SCRIPT`, AGENTS.md):**
   - Seeded mock graph captured in both light and dark modes showing: (a) Today's Daily Note with `"Scheduled for this day"` containing one open and one ticked to-do checkbox, (b) a Project/Person page with a Linked Reference actively in edit mode showing raw `[[markup]]` and the `--link` edit ring, and (c) an inline child to-do ticked off in place.

---

## 7. Risks and open questions

1. **PRD AC-1.6 interaction change:** `PRD.md` AC-1.6 currently says clicking a scheduled block navigates to its source page. Switching body-text click to edit-in-place (while bullet / breadcrumb / group-title click navigates) is the established Roam/Logseq convention and vastly better for daily use, but it **is** a behavioral change to AC-1.6 and `DESIGN.md §3.7` and should be updated explicitly in both specs in the same PR.
2. **Enter key semantics on a top-level `Hit` block:** In Roam, pressing `Enter` at the end of a top-level Linked Reference block creates a sibling in the source page (which stays transiently visible under that reference group until reload), whereas creating a *child* keeps it permanently visible inside the reference's inline children. Creating a child is simpler, never loses the newly typed line on refresh, and avoids inventing transient non-matching sibling state; however, users accustomed to Roam's sibling-split may prefer a transient sibling or `Enter` splitting only inside children. This should be decided before implementation (recommend: `Enter` at end of `hit.block` creates first child under `hit.block`; `Enter` inside a `RefChild` creates a sibling child; `Enter` mid-text of `hit.block` splits text into a first child so the referencing block retains the `[[link]]` if it was before the caret).
3. **Cache invalidation & performance on large backlink panels (AC-3.1, 2,000 backlinks):** Setting `Interest::AllPages` while `pinned_hit.is_some()` could cause unnecessary full-list rebuilds on every keystroke if `rebuild_rows` re-queries all 2,000 backlinks. Mitigation: `AppState` in debounced mode does not trigger `IndexUpdated` on plain keystrokes until 250 ms idle, and `PageView` should update the edited `Item::Hit`'s text in place (or only re-read the single edited `RefHit` / its children on local edits to `pinned_hit`) rather than recomputing the entire `linked_references` query on every keystroke.
4. **Right sidebar consistency:** Keeping the narrow right sidebar's Incoming References tab click-to-navigate (with clickable checkboxes for to-dos) avoids cramped 380 px inline editing and keeps `workspace.rs:945` untouched, but means clicking reference text behaves differently in the main pane vs. the right sidebar. Worth validating by feel once built: if the difference surprises users, the right sidebar can either adopt in-place editing too or show a clearer hover affordance (e.g., an explicit jump icon on hover).
5. **Multi-level inline children:** Currently `Store::ref_children` (`query.rs:1199-1237`) fetches only direct children (depth 1) of a referencing block. Indenting a `RefChild` beneath another `RefChild` would move it to depth 2, hiding it from the depth-1 `ref_children` preview unless `ref_children` either disallows indenting past depth 1 inside `Item::Hit` or renders the full subtree (like `push_with_embeds` at `page_view.rs:6477-6508`). Start by disallowing indent past depth 1 inside `Item::Hit` (matching the current depth-1 preview model) and only expand to nested subtrees if users ask for full-tree editing inside Linked References.

---

## Reviewer's check

This report was written by the pi coding agent with Google Gemini 4 Neon (`openrouter/google/gemini-4-neon`, high thinking), given read, search and write tools only. Its citations were then checked against `main` at `2f77580`.

**Confirmed:** `RefHit` and `RefChildren` carry no block kind or done state; `Store::linked_references` and `Store::ref_children` select neither `block_type` nor `checked`, while `Store::block_preview` does; `reference_row` draws every referencing block and inline child with a literal `•` and opens the source page on any click outside a link; `PageView::row_index` only matches `Item::Row`; `TasksView::toggle` ticks a to-do on another page through `Store::set_block_kind`; PRD AC-1.6 says clicking a scheduled block navigates to its source page. Among the other candidates: `Cmd+F` is unbound, `FOCUS_RING` is defined but unused, and `list_trash` / `empty_trash` have no caller in `crates/utopia-ui/src`.

**Line numbers that are off** (the code is as described, a few lines away):

| Cited | Actual |
|---|---|
| `reference.rs:137` (the `•` bullet) | `reference.rs:142` |
| `query.rs:163-167` (`RefChildren`) | `query.rs:169-172` |
| `theme.rs:442` (`highlight_bg`) | `theme.rs:445-446` |
| `page_view.rs:6455` (`push_with_embeds`) | `page_view.rs:6385` |
| `page_view.rs:3654-3685` (`rich_element`) | starts at `page_view.rs:3608` |
| `page_view.rs:2165-2185` ("Scheduled for this day") | the label is drawn at `page_view.rs:6616`; 2165 builds the feed's day headers |

Not checked: the claims about the editor-event handling ranges in §5.3 and the performance estimate in §7.3. This is a proposal: it changes AC-1.6's behaviour, so it goes through the PRD before any code (risk R8).
