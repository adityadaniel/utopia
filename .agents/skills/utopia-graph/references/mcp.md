# Utopia over MCP

`ut mcp --graph <file>` is an MCP server on stdio with six read tools (`search`,
`list_pages`, `read_page`, `read_block`, `get_backlinks`, `run_query`) and four write tools
(`append_blocks`, `update_block`, `move_block`, `delete_block`). Each tool's description and
schema come with the server; this file covers what they do not say.

## Is it connected?

The tools appear under the server name the user chose, usually `utopia` (in Claude Code:
`mcp__utopia__search`, …). Each server is pinned to one graph by its `--graph`. A server
started with `--read-only` has only the six read tools: that is the user's choice for that
client, not a missing setup.

If no `utopia` server is connected at all:

- **Set it up for good (the user does it).** `ut mcp config claude-code --graph <file>`
  (or `codex`, `claude-desktop`) prints the entry with absolute paths, e.g.
  `claude mcp add --scope user utopia -- /path/to/ut mcp --graph /path/to/Notes.utopia`.
  The tools appear in the next session. For a client that must never write, add
  `--read-only` at the end of that command (for Claude Desktop, as a last item of `args`).
- **One call now, from the shell.** `scripts/mcp-call.sh` in this skill's folder (call it by
  its absolute path) runs one tool call through `ut mcp`. Never use it to do what a connected
  server refused, lacks or awaits approval for.

  ```bash
  call=/path/to/utopia-graph/scripts/mcp-call.sh
  "$call" "$graph" read_page '{"page": "today"}'
  "$call" "$graph" update_block <<'JSON'
  {"id": "01M8P60VVK3BG8P02GHMRW2BRR", "checked": true, "if_rev": "33e74263ee43"}
  JSON
  ```

  It needs `jq`; `$UT` is the path of the binary when `ut` is not on `PATH`. Put arguments
  that hold note text in the heredoc, not on the command line. Exit 0: the result is on
  stdout. Exit 1: the tool refused or failed (text on stderr); read back before retrying a
  write unless the text says nothing was written. Exit 2: the call never reached a tool. Exit 3: the outcome is unknown; read back
  before you try a write again.

## Access: off until the user turns it on

Each graph has an access level set by the user in Utopia, Settings → Assistants: Off (the
default), Read, or Read and write, and a switch, "Run while Utopia is closed". Nothing you
pass raises it. Pass these refusals on as they are and stop; none of them wrote anything:

| The tool answers | Meaning |
|---|---|
| `Assistant access is off for this graph. Turn it on in Utopia: Settings → Assistants. Nothing was read or written.` | No access. |
| `This graph gives assistants read access only. Change it in Utopia: Settings → Assistants. Nothing was written.` | Reads only. |
| `Utopia is not running. Open Utopia, or turn on "Work when closed" …` | The app is closed and the switch is off. |
| `Utopia has this graph open but does not answer calls from assistants, …` | Another process holds the graph and takes no calls. Try once more after a few seconds. |
| `This client runs in read-only mode (utopia mcp --read-only). Nothing was changed.` | This server is read-only. |

A write refused this way has no CLI fallback. After any other failed write, read back
before retrying unless the text says nothing was written. There is no call that only
reports the level: just make the call.

`ut sync status --graph <file>` says `owner: free` when no process holds the graph. A write
then runs without the app: it is not synced until Utopia or `ut sync` next runs, and the
answer of `delete_block` says that no undo exists. Say so when you report it.

## The outline format

`read_page` and `read_block` print an outline, two spaces per level; each block ends with
its id (a block of several lines carries it on its last line). `search`, `get_backlinks`
and `run_query` print flat lines, `Page: text {id:…}` or under `## Page`, with no to-do or
heading prefix.

```text
- Met [[Ana Lovelace]] about the [[Atlas Launch]] timeline {id:01M8P5ZCQ2ES6RN3WD4G2ZGT27}
  - [ ] Send her the migration notes {id:01M8P5ZCQ26BT2DDE0YAGJHQJN}
- ## This week {id:01M8P5ZCQFN088Z9KJCN6KGGPF}
```

- `{id:…}` is not part of the text. Pass the id to `read_block`, `update_block`,
  `move_block`, `delete_block`, or as `parent`/`after`.
- `[ ] ` / `[x] ` mark a to-do, `## ` a heading, `> ` a quote. **A block whose text merely
  starts with `[ ] ` prints the same way** but is not a to-do; `run_query` with
  `{and: [[TODO]]}` lists only real ones.
- `page` in `read_page`, `append_blocks` and `move_block` takes a title, an alias, `today`,
  `yesterday` or `YYYY-MM-DD`. `get_backlinks` takes a title or alias, or a day as
  `YYYY-MM-DD` (not `today`). A day with no note reads as empty; a read never creates a page.
- `list_pages` leaves out the daily notes unless you pass `"include_daily": true`.
- `read_page` and `read_block` cut a result at 24 KB; the last line gives an `after` id to
  continue with. `search` and `run_query` return at most `limit` results (default 20, at most
  100; `search` counts pages and blocks separately) and cannot continue: when a group has
  exactly `limit`, there may be more.

## Recipes

**Add a to-do to today.** `append_blocks` cannot set a kind, and `[ ] ` in its text stays
text. Append the words, then make that block a to-do:

1. `append_blocks` `{"page": "today", "markdown": "- Book the venue for the [[Atlas Launch]] party", "create": true}`
   answers `The new block is 01M8P60VVK3BG8P02GHMRW2BRR; …`. (`create` makes the day's
   note if nothing was written that day yet; without it the call fails, writing nothing.)
2. `update_block` `{"id": "01M8P60VVK3BG8P02GHMRW2BRR", "kind": "todo"}`.

For several, append one outline and convert each id; the answer gives the first and last,
so read the page for the ones between. If step 2 fails, the words are already on the page:
do not append again; retry step 2, or tell the user.

**Tick a to-do.**

1. Find it: `run_query` `{"query": "{and: [[TODO]]}", "limit": 100}` lists the open to-dos by
   page; `{and: [[TODO]] [[Atlas Launch]]}` only those on, under or linking that page, and
   `[[DONE]]` the ticked ones. Or `search` for its words. If more than one could match, ask.
2. `read_block` `{"id": …}`: its first line is `rev: e4496ebad857`.
3. `update_block` `{"id": …, "checked": true, "if_rev": "e4496ebad857"}`. Untick with
   `false`. The answer shows `[x]`; the rev stays the same, because it covers the text only.

If it answers `the block changed since it was read`, nothing was written: read the block
again, check it is still the one meant, and retry with the new rev.

**Reword a block.** `read_block`, then `update_block` with the whole new `text` (Utopia
markup) and `if_rev`. If `read_block` said the block's text `is cut short`, you have not
seen all of it: do not send `text`, tell the user. An empty `text` is refused.

**Write an outline, or to another page or day.** `append_blocks` with `page` and a
Markdown outline (`- ` per block, two spaces per level). It goes at the end of the page, or
under the block named by `parent`. A page that does not exist, including a day with no note
yet, is refused unless you pass `"create": true`. For `today` or a date, always pass it. For
a title, check it with `search` or `list_pages` first: `create` turns a typo into a page.

**What does the user know about X.** `search` `{"query": "X"}` for matching pages and
blocks, `read_page` for a page, `get_backlinks` `{"page": "X"}` for every block that links
to it, `read_block` for a block with its children. Quote what you found and name its page.

**Move a block.** `move_block` `{"id": …, "page": "Home", "parent": …, "after": …}`. With
neither `parent` nor `after` it becomes the **first** block of the page. Unless the user
said where, put it last: `read_page` the target and pass its last top-level block's id as
`after`. The target page must exist (`move_block` has no `create`). Ids do not change.

**Delete a block.** It removes the block and everything under it, as a tombstone, with no
`if_rev`. First `read_block` it and tell the user what goes (the block and how many below
it); delete only once they confirm. The answer says whether an undo exists.

## Limits

- `update_block` requires `if_rev`; a call without it writes nothing. `if_rev` covers the
  text only; `move_block` and `delete_block` take none.
- An outline over 2,000 blocks or deeper than 12 levels is refused whole.
- Codex 0.169.0 with approval policy `never` refused `update_block` and `delete_block`,
  which are marked destructive; such a client needs a policy that can ask.
