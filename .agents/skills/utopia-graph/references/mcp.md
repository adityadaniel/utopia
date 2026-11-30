# Utopia over MCP

`ut mcp --graph <file>` is an MCP server on stdio with six read tools (`search`,
`list_pages`, `read_page`, `read_block`, `get_backlinks`, `run_query`) and four write tools
(`append_blocks`, `update_block`, `move_block`, `delete_block`). Each tool's description and
schema come with the server; this file covers what they do not say.

## Is it connected?

The tools appear under the server name the user chose, usually `utopia` (in Claude Code:
`mcp__utopia__search`, `mcp__utopia__read_page`, …). Each server is pinned to one graph by
its `--graph`. If the tools are not there, there are two ways on:

- **Set it up for good (the user does it).** `ut mcp config claude-code --graph <file>`
  (or `codex`, `claude-desktop`) prints the entry with the absolute paths filled in, e.g.
  `claude mcp add --scope user utopia -- /path/to/ut mcp --graph /path/to/Notes.utopia`.
  Show it to the user; the tools appear in the next session. Appending `--read-only` to
  that command gives a client that can never write.
- **One call now, from the shell.** `scripts/mcp-call.sh` in this skill's folder (it is not
  on `PATH`: call it by its absolute path) runs one tool call through `ut mcp` and prints the
  result (exit 0), or the tool's refusal on stderr (exit 1):

  ```bash
  call=/path/to/skills/utopia-graph/scripts/mcp-call.sh
  "$call" "$graph" read_page '{"page": "today"}'
  "$call" "$graph" update_block <<'JSON'
  {"id": "01M8P60VVK3BG8P02GHMRW2BRR", "checked": true, "if_rev": "33e74263ee43"}
  JSON
  ```

  It needs `jq`; `UT` names the binary when it is not `ut` on `PATH`. Pass arguments through
  a quoted heredoc when the text has quotes in it. The access level below applies the same.

## Access: off until the user turns it on

Each graph has an access level, off by default, set by the user in Utopia: Settings →
Assistants (Off, Read, Read and write, and "Work when closed"). Nothing you pass raises it.
These refusals write nothing; pass them on to the user as they are and stop:

| The tool answers | Meaning |
|---|---|
| `Assistant access is off for this graph. Turn it on in Utopia: Settings → Assistants.` | No access at all. |
| `This graph gives assistants read access only. …` | Reads work; writes need "Read and write". |
| `Utopia is not running. Open Utopia, or turn on "Work when closed" …` | The app is closed and calls may only run through it. |
| `Utopia has this graph open but does not answer calls from assistants, …` | Another process holds the graph and takes no calls (a short `ut` command, or an app started before access was on). Try once more after a few seconds, then pass the text on. |
| `This client runs in read-only mode (utopia mcp --read-only). Nothing was changed.` | This server entry is read-only. |

Do not write `<config>/mcp/<key>.json` to change any of these. A refused write has no CLI
fallback: the CLI cannot edit, so tell the user and stop. There is no call that only reports
the level, and none is needed: every refusal writes nothing, so just make the call.

`ut sync status --graph <file>` says `owner: free` when no app holds the graph. If calls
work then, "Work when closed" is on, and a write runs without the app: it is not synced
until Utopia or `ut sync` next runs, and it has no undo step. Say so when you report a write made that
way.

## The outline format

`read_page` and `read_block` print blocks as an outline, two spaces per level, each line
ending with the block's id (`search`, `get_backlinks` and `run_query` print a flat list,
`Page: text {id:…}` or grouped under `## Page`, with no to-do or heading prefix):

```text
- Met [[Ana Lovelace]] about the [[Atlas Launch]] timeline {id:01M8P5ZCQ2ES6RN3WD4G2ZGT27}
  - [ ] Send her the migration notes {id:01M8P5ZCQ26BT2DDE0YAGJHQJN}
- ## This week {id:01M8P5ZCQFN088Z9KJCN6KGGPF}
```

- `{id:…}` is not part of the text. Pass the id to `read_block`, `update_block`,
  `move_block`, `delete_block`, or as `parent`/`after`.
- `[ ] ` / `[x] ` mark a to-do, `## ` a heading, `> ` a quote. **A block whose text merely
  starts with `[ ] ` prints the same way** but is not a to-do. `run_query` with
  `{and: [[TODO]]}` lists only real ones.
- Every tool's `page` takes a title, an alias, `today`, `yesterday` or `YYYY-MM-DD`. A day
  with no note reads as empty; a read never creates a page.
- `list_pages` leaves out the daily notes unless you pass `"include_daily": true`.
- A result over 24 KB is cut and its last line gives an `after` id: call again with it.

## Recipes

**Add a to-do to today.** `append_blocks` cannot set a kind, and `[ ] ` in its text stays
text. Append the words, then make that block a to-do:

1. `append_blocks` `{"page": "today", "markdown": "- Book the venue for the [[Atlas Launch]] party", "create": true}`
   answers `The new block is 01M8P60VVK3BG8P02GHMRW2BRR; …`. (`create` makes the day's
   note if nothing was written on that day yet; without it the call fails with
   `No page titled "…"` and writes nothing.)
2. `update_block` `{"id": "01M8P60VVK3BG8P02GHMRW2BRR", "kind": "todo"}`.

For several to-dos, append them all in one outline and convert each id; the answer gives the
first and last id, so read the page to get the ones between. If step 2 fails, the words are
already on the page as a plain bullet: do not append again; retry step 2, or tell the user.

**Tick a to-do.**

1. Find it: `run_query` `{"query": "{and: [[TODO]]}"}` lists every open to-do, grouped by
   page; `{and: [[TODO]] [[Atlas Launch]]}` only those on, under or linking that page, and
   `[[DONE]]` the ticked ones. Or `search` for its words.
   If more than one could match, ask which.
2. `read_block` `{"id": …}`: its first line is `rev: e4496ebad857`.
3. `update_block` `{"id": …, "checked": true, "if_rev": "e4496ebad857"}`. Untick with
   `false`. The answer shows `[x]`; the rev stays the same, because it covers the text only.

If it answers `the block changed since it was read`, nothing was written: read the block
again, check it is still the one the user meant, and retry with the new rev.

**Reword a block.** `read_block`, then `update_block` with `text` and `if_rev`. Send the
whole new text in Utopia markup; an empty `text` is refused. The answer gives the new rev.

**Write an outline, or to another page or day.** `append_blocks` with `page` and a
Markdown outline (`- ` per block, two spaces per level). It goes at the end of the page, or
under the block named by `parent`. A page that does not exist, including a day with no
note yet, is refused (`No page titled "…"`) unless you pass `"create": true`. For `today`
or a date, always pass it. For a title, check it with `search` or `list_pages` first,
because `create` turns a typo into a new page.

**What does the user know about X.** `search` `{"query": "X"}` for the matching pages and
blocks, `read_page` for a page, `get_backlinks` `{"page": "X"}` for every block that links
to it (grouped by page), `read_block` for a block with its children. Quote what you found
and name the page it is on.

**Move a block.** `move_block` `{"id": …, "page": "Home", "parent": …, "after": …}`. With
neither `parent` nor `after` it becomes the **first** block of the page. Unless the user
said where, put it last: `read_page` the target and pass its last top-level block's id as
`after`. The target page must exist; a day with no note yet answers `no page titled "…"`,
and `move_block` has no `create`. The block and its children keep their ids.

**Delete a block.** Only after the user confirmed which one. `delete_block` removes it and
everything under it, as a tombstone. When the app is open its Cmd+Z restores it; when the
call ran with the app closed, the answer says no undo exists.

## Limits

- With the app closed (and "Work when closed" on) a write is saved but not synced until the
  app next runs, and leaves no undo step.
- `if_rev` covers the text only; `move_block` and `delete_block` take none.
- An outline over 2,000 blocks or deeper than 12 levels is refused whole.
- Codex's default approval policy (`never`) refuses `update_block` and `delete_block`,
  which are marked destructive; the user needs a policy that can ask.
