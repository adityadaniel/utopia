# 0021. Markdown import reads the files, as the inverse of the export

Status: Accepted (2026-12-23). Source: `crates/utopia-core/src/vault_import.rs`,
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
   does. A new alias from the file is added to the page. An alias that names another page
   or a date is skipped and reported.
6. **A repeat import** (MI-9) follows `import_roam_json`: a block keeps its `^id` when the id is
   free and gets a fresh one when it is taken. So a second import appends a second copy. The
   references inside that copy point to the copy.
7. **A dry run** imports into a temporary copy of the graph and deletes it. The counts are
   the real ones, and the graph file is not opened.
8. **A link keeps the words it shows.** Utopia has no link with a separate display text. When
   the words name the same page (its title, an alias or the same day), the link becomes
   `[[words]]`, which is what the export was made from. When they do not, it becomes
   `words ([[Title]])`. A block link with its own words becomes `words ((id))`. A link to a
   heading becomes `[[Title]] > Heading`, because Utopia links to pages and blocks only.
9. **One page is one transaction.** A background worker reads and parses the folder and
   copies the attachments. The store then writes page by page: the new page, its aliases and
   its blocks go in one flush. The app does this in steps of about 8 ms and waits for the
   writer off the UI thread, so typing and scrolling continue.

10. **Speed (MI-11).** One transaction for each page made the first version take 25 to 34 s for
    100,000 blocks, for two reasons that are not about Markdown. Writing a page that is new to
    the index read the whole `block` table to look for its old rows. A page with no row before
    cannot have block rows (foreign key), so that read is now skipped; sync, `import-roam` and
    `doctor --rebuild` use the same path. And SQLite moved the WAL into the file every 4 MB.
    During an import, and only then, it does so every 64 MB, and once more at the end. The
    normal limit stays for typing, because the WAL reaches the disk for certain only at that
    moment.

11. **A note's title is its name, without the folder (MI-4).** The first version used
    `Folder/Note`. In a real vault that filled every title and link, and a new `[[Note]]` made
    an empty page. Now the folder is in the title only when two notes have the same name.
    Else it is kept as a `folder::` property, so it is not lost. The export does not read that
    property: it writes one flat folder, as before (the owner's decision). The price is that a
    note can have the name of a page that is already in the graph and is then added to it
    (MI-6), so the summary and `--dry-run` name those pages.

## What a plain Obsidian vault keeps and loses

| In the vault | In Utopia |
| --- | --- |
| Paragraphs, lists, tasks, quotes, fenced code, `#` to `###` | The same block kinds |
| `####` to `######` | A `###` heading; it still nests by its real level; reported |
| Callouts, tables, footnotes, HTML, `%%comments%%`, `---` | Plain text, every line kept |
| The folder of a note | A `folder::` property, or part of the title when two notes share a name |
| Frontmatter `tags` | A `tags:: #a #b` block at the top |
| Other frontmatter keys | A `key:: value` block; nested YAML keeps its lines |
| `[text](Note.md)`, `![](image.png)` | A page link, an attachment |
| `*italic*`, `==mark==`, `#a/b` | `_italic_`, `^^mark^^`, `#[[a/b]]` |
| An image size (`![[a.png\|300]]`) | Kept in the image's name, not applied |
| A part of a linked file, such as a Base view (`![[Books.base#To read]]`) | Kept in the link's name; Utopia does not draw Bases |
| A link to a missing note | Creates the page |
| A link to a missing file | Kept as text; reported |
| A file that no note links | Not imported; reported |

## Consequences

- A folder that Utopia wrote comes back with the same Markdown files and attachments, byte for
  byte. A test does this for a small graph with every kind of block and link, and for a
  seeded graph of 1,000 pages. A second test does it for 20,000 random pages without a store.
- `graph.json` and `graph.opml` of the second export differ, because a new graph has new ids and
  times. The comparison leaves them out.
- These things are not in the Markdown, so an import cannot bring them back: when a block was
  created, a PDF highlight's rectangle (the page number is kept; reported), and which blocks were
  collapsed.
- `==` in a block's text is a known gap of the export: it becomes a highlight in Obsidian and
  comes back as one.
- The import cannot tell an edited Utopia folder from an unedited one. A link typed in Obsidian to a
  note that does not exist stays unresolved in that case, and its page is not created.
- An import that is stopped (the app quits, the disk is full) leaves complete pages and no half
  page. A second import then appends the pages that are already there again.
- There is no undo for an import. `--dry-run` shows what it would do.
- The result has not been opened in Obsidian itself; it is not installed where this was built.
