# `ut` details

## Export

`ut export "$graph" <folder>` prints `exported N pages to <folder>`. It writes into the
folder you give it, overwriting files of the same name, so give it the empty folder the user
named. Opening an older graph can upgrade the graph file; no note changes.

To search or read a snapshot (only when the user asked for one), run the export and every
read of it in **one** shell command, so the copy is removed even when a step fails:

```bash
snap=$(mktemp -d) || exit 1; trap 'rm -rf "$snap"' EXIT
ut export "$graph" "$snap" >/dev/null || exit 1
grep -ril -- 'atlas' "$snap"/*.md
cat "$snap/Atlas Launch.md"
```

What is in the folder:

- One Markdown file per live page, named after its title (made safe for the file system,
  shortened, and suffixed when two names differ only in case; daily notes as
  `2026-11-30.md`). The folder opens as an Obsidian vault: a page reads as a document, not
  an outline, and a link whose text is not its file's name is written `[[file|text]]`
  (an alias, or a day as `[[2026-11-30|November 30th, 2026]]`). The files are for reading:
  some characters are escaped for Markdown, so take exact block text from `graph.json`.
- `graph.json`, the stable form: every page with `title`, `kind` (`page` or `daily`),
  `daily_date`, `aliases` and a `blocks` tree whose blocks have `id`, `text`, `kind`
  (`bullet`, `numbered`, `todo`, `heading`, `quote`, `code`), `checked` and `children`.
- `graph.opml`, and a subfolder with the attachments the pages reference (those whose bytes
  are on this device).

The three are written one after another, so an edit made meanwhile can be in one and not
another. A page is often reached through links: search for its title, `#title` and its
aliases as plain text too, not only as `[[Title]]`. Open to-dos:

```bash
jq -r '.pages[] | .title as $p | .blocks[] | recurse(.children[])
       | select(.kind == "todo" and (.checked | not)) | "\($p): \(.text)"' "$snap/graph.json"
```

## Import a Markdown folder

`ut import-markdown "$graph" <folder> --dry-run` prints the summary and writes nothing: how
many pages it would create and append to, how many blocks and attachments, and one `not fully
mapped: <file>: <reason>` line for each thing that does not come in as it is. The same command
without `--dry-run` does it. The folder can be what `ut export` wrote or a plain Obsidian vault.

- It only adds. A page that exists gets the blocks after its own, and a repeat import adds
  every block again. There is no undo, so show the user the dry run first.
- A note's title is its file name. Its folder becomes a `folder::` property, or part of the title
  (`Folder/Note`) when two notes have the same name. A note with the name of a page that is
  already in the graph goes to the end of that page: the summary names each one (`added to the
  end of your page "Books"`). `ut export` writes one flat folder and does not use `folder::`.
- The `.md` files are read, not `graph.json`. Ids that nothing referenced and the created
  times are not in them, so they are new.
- It creates the graph when the file does not exist, and it stops when the app has it open.

## Sync

- `ut sync status --graph "$graph"`: mode, target, graph id, whether secrets are present
  (`stored` also when only an environment variable supplies one for this run), last sync, `pending` changes (with sync Off they wait for sync to be turned on; that is normal)
  and `owner:` (`free`, or another process).
- `ut sync inspect --graph "$graph"` compares this device with the destination. Exit 0: no
  findings in the page list, pull positions and unsent changes; page copies are compared only
  with `--deep` or `--page <page>`. Exit 1: it found something, or could not reach the destination (read which).
  Exit 2: sync is Off for this graph.
- `ut sync --graph "$graph"`, only when the user asks: exit 0 synced, 1 failed, 2 sync is Off,
  3 another process holds the graph (the app syncs it if its sync is on; a plain `serve-api`
  does not), so nothing was synced by this command.
- `ut sync setup` and `config` change the sync settings; `ut sync repair` makes the next sync
  compare every page with the destination. All three only on request. A token or E2E
  passphrase is typed by the user at the prompt, never put in the command.
- Status creates the graph's `.owner` file if it is missing, and inspect of a shared folder
  can create its `pages/` folder; neither changes a note.
