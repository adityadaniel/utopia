# 0020. Reversed refusals: depth, iOS Connect, and the MCP outline

Status: Accepted (2026-12-23). On 2026-12-23 the owner answered "follow the PRD": where the PRD
says something, it wins. Decision 1 is PRD §6.1 and FR-2.9 as written, so it stands. The PRD
gives no number for the outline cap (decision 5), so the measured 5,000 stays. Source: issue
#146 (audit batch 4). PRD §6.1, FR-2.9, §13.8 (MC-8, MC-10), ios-prd IO-10. Code:
`crates/utopia-core/src/outline/drop.rs`, `crates/utopia-core/src/markdown.rs`,
`crates/utopia-store/src/extras.rs` (`drop_block_to_page`), `crates/utopia-store/src/append.rs`,
`crates/utopia-api/src/lib.rs` (`MAX_OUTLINE_BLOCKS`), `crates/utopia-mcp/src/tools.rs`,
`mobile/ios/UtopiaMobile/Draft.swift`, `mobile/ios/UtopiaMobile/Setup.swift`.

## Context

The audit found that the code refused to make a block deeper than 12 levels in many places:
Vim `J` and `p`, a Vim cut put on another page, the MCP tools `append_blocks` and
`move_block`, and the iPhone draft. Tab on the desktop had no such limit. The PRD says
something different:

- §6.1: "Indentation depth is unbounded in the model; the UI caps visual indent at 12
  levels and shows a depth badge beyond that."
- FR-2.9: drag-and-drop rejects an invalid drop ("own descendant, depth > 12") with a shake.

So the limit was a rule for one gesture, and the code made it a rule for the model. The
owner did not ask for that. The audit found three more refusals of the same kind: the
iPhone's Connect wanted a token and a passphrase, `append_blocks` dropped the kinds that
`read_page` writes, and `update_block` refused an empty text. Its block cap of 2,000 had no
measurement behind it. This ADR records the lead's decisions for each. Each decision below
can be reversed by the owner.

## Decision

### 1. Depth is unbounded; only drag-and-drop refuses depth > 12

- `utopia_core::outline::drop_to` is the same-page drop. It refuses a drop that puts a
  block or one of its descendants deeper than 12 levels (`MAX_DROP_DEPTH`). The cycle
  check comes first, as before.
- `Store::drop_block_to_page` is the drop onto another page, with the same check.
- The editor's drag uses only these two. A refused drop writes nothing.
- Tab, paste, Vim `J`, Vim `p` (a yank or a cut, on the same page or on another page) do
  not check depth.
- The MCP tools `append_blocks` and `move_block` (`Op::AppendOutline`, `Op::MoveBlock`,
  `outline::move_to`, `Store::move_block_to_page`, `Store::append_outline`) do not check
  depth. An agent is not dragging. A move into the block's own subtree still fails.
- The iPhone draft (`Draft.swift`) and `utopia-ffi` (`append_outline`, `append_children`)
  do not check depth. The phone's rows draw at most 12 indents in
  (`Draft.visualIndent`). The phone has no depth badge yet. ios-prd rule 6, AC-3.7 and
  AC-11.4 now say this.
- The row draws a block at most 12 indents in (`MAX_VISUAL_DEPTH`). A block deeper than
  that shows a "depth N" chip after its text (DESIGN.md §3.12). This was already built; a
  layout test now holds it (`crates/utopia-ui/tests/layout/depth.rs`).

### 2. iOS Connect needs only the relay URL and the graph id

- The Mac's Settings → Sync and `utopia_ffi::Graph::sync` accept no token (an anonymous
  relay on the LAN) and no passphrase (a plaintext relay). The phone's Connect button
  wanted both. Now it wants the relay URL and the graph id (`ConnectFields` in
  `mobile/ios/UtopiaMobile/Keychain.swift`).
- With no passphrase, Connect asks first: "Connect without a passphrase?" The notes go to
  the relay unencrypted.
- The core still checks the relay (`VerifiedTarget`, PR #151 and #158). A plaintext phone
  against an encrypted relay is refused and pushes nothing
  (`crates/utopia-ffi/tests/verified_sync.rs`).

### 3. `append_blocks` keeps the block kinds that `read_page` writes

- `read_page` writes a kind as a prefix after the `- `. `append_blocks` used to keep the
  prefix as text and make a bullet. Now one parser in `utopia_core::markdown`
  (`split_kind_prefix`, `kind_prefix`, `parse_block_outline`) reads and writes them:
  `[ ] `, `[x] `, `> `, `# `, `## `, `### `, `1. ` (numbered) and `` ``` `` (code).
  `update_block` uses the same parser to strip a copied line.
- A line with no list marker, indented under a block, is the next line of that block's
  text. This makes a code block and any multi-line block round-trip.
- The whole outline is still one transaction and one undo step.
- The cost: a bullet whose text starts with one of the prefixes comes back as that kind. A
  text line that starts with `- ` comes back as a child block. There is no escape.
- The editor's paste (FR-2.10) still uses `parse_outline`, which reads every line as a
  block. Only `Op::AppendOutline` changed.

### 4. `update_block` accepts an empty text

- The MCP tool refused an empty `text`. The op and `PATCH /v1/blocks/{id}` accepted it. Now
  the tool accepts it too, and the block becomes empty. A copied line that is only its
  `{id:…}` marker also empties the block.
- It is one undo step, and a stale `if_rev` still writes nothing (MC-10). The tool keeps
  `destructiveHint: true`, so a client can ask the person first.

### 5. `MAX_OUTLINE_BLOCKS` is 5,000, from a measurement

The open app runs each `/v1/op` call on its UI thread (the inbox loop in
`crates/utopia-app/src/main.rs` calls `call.run(&mut store)` inside `cx.update`). So the
time of one `append_blocks` call is time the window does not answer.

Measured on 2026-12-23 on this Mac (Apple silicon, release build), one outline of lines
like `- line N with [[Ana]] and some words`, four levels deep:

| Blocks | `handle` on a debounced store, as in the app (`tests/outline_cap.rs`) | `POST /v1/op` to `ut serve-api`, end to end |
|---|---|---|
| 2,000 | 32 ms | 58 ms |
| 5,000 | 81 ms | not measured |
| 10,000 | 185 ms | 341 ms |
| 50,000 | 1,736 ms | refused: 413, the body is over the API's 2 MB limit |

The cap is 5,000: one call then stays under the 100 ms budget the PRD uses for a panel
(AC-3.1), so the window stalls for less than that. 10,000 is a visible stall of about
0.2 s. Rerun the measurement with
`cargo test --release -p utopia-api --test outline_cap -- --ignored --nocapture`. The
re-render after the call is not in these numbers.

## Consequences

- A page can hold blocks at any depth. The model, the store, sync and `doctor` never had a
  limit, so no data changes.
- A drag onto a block at the twelfth level is still refused. Other paths do not refuse.
  The editor has no shake animation for a refused drop: the drop is ignored on the same
  page, and a drop onto another page shows the store's error. This is not new.
- The phone can connect to an anonymous or a plaintext relay, as the Mac can.
- An agent can copy a page with its kinds, and can empty a block. One call can now send
  up to 5,000 blocks; before, the limit was 2,000. A larger outline is still refused and
  writes nothing.
