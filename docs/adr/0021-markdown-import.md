# 0021. Markdown import reads the files, as the inverse of the export

Status: Proposed (2026-12-23). Source: `crates/utopia-core/src/vault_import.rs`,
`crates/utopia-store/src/import_markdown.rs` (PRD Appendix B.2 MI-1 to MI-11, §2.3
principles 7 and 8, G4). Changes ADR 0016 where the round trip showed a gap.

## Context

Steph Ango's "File over app" (https://stephango.com/file-over-app, 2023) asks tool makers to
"accept that all software is ephemeral, and give people ownership over their data." Files
have to be in formats that are easy to retrieve and read, and they must outlive the app.

Utopia could already write its graph as an Obsidian vault (ADR 0016), but it could not read
one. The files were a way out and not a way back in. ADR 0016 records that no importer read
paragraphs and sections back into blocks.

## Decision

1. **The graph stays where it is.** SQLite and Loro hold the notes. There is no mirror folder,
   no file watcher and no background file writing. Files are written only on an export.
2. **The `.md` files are the source, not `graph.json`.** JSON would restore more (ids, times),
   but an edit made in another app would be lost without a word. One thing is read from
   `graph.json`: whether its first bytes say `utopia-export`. In such a folder a link with no
   file was unresolved in the graph too, so its page is not created (that would add a file to
   the next export), and `.md` files in `attachments/` are attachments. In any other folder a
   link to a missing note creates the page, as `import-roam` does.
3. **The parser is pure** (`utopia_core::vault_import`): text in, blocks out. The store turns
   file links into page links, because only the store knows what a title resolves to.
4. **An escape is removed only when the export would write it back.** ADR 0016 puts a
   backslash before a line that would start a construct. The import drops a backslash only if
   escaping the result gives the same line again, so no rule is kept twice.
5. **Existing pages** (MI-6) get the imported blocks after their own, as `import_roam_json`
   does. An alias that names another page or a date is skipped and reported.
6. **A repeat import** (MI-9) follows `import_roam_json`: a block keeps its `^id` when the id is
   free and gets a fresh one when it is taken. So a second import appends a second copy. The
   references inside that copy point to the copy.
7. **A dry run** imports into a temporary copy of the graph and deletes it. The counts are
   the real ones, and the graph file is not opened.
