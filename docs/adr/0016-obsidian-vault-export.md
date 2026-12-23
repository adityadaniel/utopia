# 0016. The Markdown export is an Obsidian vault, written as documents

Status: Accepted (2026-11-30). Source: `crates/utopia-core/src/vault.rs`,
`crates/utopia-store/src/export.rs` (PRD Appendix B.1 EX-1 to EX-9, G4, §2.3 principle 8,
§10.3.1, FR-2.15, rule 3).

## Context

The owner asked that the folder `utopia export` writes open as an Obsidian vault, and that a
page stop being one `-` bullet list: "yes utopia is outliner, but doesn't mean it should
have outline list when we export as markdown."

The previous export wrote `# Title` and then every block as `- text`, nested by two spaces.
It kept every link exactly as typed, so in Obsidian a link to an alias, to a title whose
file name had to be sanitized, to a ` (2)` clash or to a day (`[[November 30th, 2026]]`
while the file is `2026-11-30.md`) pointed at a note that does not exist. Attachments were
copied to `blobs/<sha256>` with no extension, so Obsidian could not preview them.
`((block refs))`, `{{embed}}`, `{{pdf}}`, `{{highlight}}` and `^^highlight^^` meant nothing
there.

The same outline renderer (`blocks_to_markdown`, `subtree_to_markdown`, `parse_outline`)
also serves copy and paste, templates and the MCP outline, which AGENTS.md pins. It stays
as it was. The export gets its own renderer.

## Decision

The renderer is `utopia_core::vault::page_document`. It is pure: the store hands it a
`VaultLinks` (page target → file name, block id → file and anchor, attachment hash → path,
the anchors this page carries). `utopia_store::export::write_markdown` builds that once per
export from the snapshot.

1. **Top-level blocks are paragraphs**, separated by a blank line, with no list marker.
2. **Kinds are native Markdown.** A heading is `#`/`##`/`###`, a quote is `> ` on each
   line, and code is a fenced block. Its language comes from the first line, using the
   same closed list the editor uses (`utopia_core::markdown::code_language`, moved here
   from `utopia-ui`, PG-5). The fence is one backtick longer than any run in the code. A
   numbered block is `1.`, numbered in sequence, and a to-do is `- [ ]` / `- [x]`.
   Adjacent to-dos and adjacent numbered blocks form one tight list.
3. **Children.** A heading's children are its section: they render as top-level content
   under it, at every depth of heading. The children of any other block become a list
   directly under it, with no blank line, so CommonMark reads it as a list and not as a
   code block. Each child's indent is its parent's marker width (2 for `- `, 3 for `1. `),
   and multi-line children continue at that width.
   - When a top-level to-do or numbered run would directly follow such a list, the blank
     line between them does not end the list in CommonMark: the run would join the
     previous block's children. That run uses `*` (`* [ ]`) or `1)` instead, which starts
     a new list. Obsidian's documented task syntax and its Tasks plugin accept any bullet
     marker, so `* [ ]` should still be a task; this is not verified in Obsidian (below).
   - A carriage return (`\r\n` or a lone `\r`, which an API write, an import or a synced
     edit can carry) is a line break, as CommonMark reads it. Each line of a block's text
     loses its leading and trailing spaces and tabs, and blank lines at the start and end
     of a block are dropped. Leading spaces mean nothing in
     Utopia's rendering, but in Markdown they nest a paragraph into the list above it or
     make an indented code block.
   - A line that would then start a Markdown construct gets a backslash before its
     marker, so a block's text never changes the document's structure. The constructs
     are: `# `, `> `, `- `, `* `, `+ `, `1. `, `1) `, a thematic break, a `===` or `-`
     underline, a fence, a link reference or footnote definition (`[1]:`, `[^1]:`, and a
     label opened on one line and closed with `]:` on a later one), an HTML block start
     as CommonMark defines it, and a table delimiter row (`--- | ---`). The HTML starts
     are `<!--`, `<?`, `<!` and a letter, `<![CDATA[`, `<pre`, `<script`, `<style` or
     `<textarea`, a block-level tag (`<details>`, `</div>`, …), and a line holding only
     one tag. An autolink (`<https://…>`, `<a@b.co>`) and inline HTML inside a line
     (`<b>bold</b> text`) are not block starts and are left alone.
   - A bullet or numbered child whose text starts with `[ ]`, `[x]` or `[X]` and a space
     gets `\[`, since GFM would make it a task. At top level it is a paragraph, which
     needs nothing. A heading that ends in ` #` keeps it (`## Issue \#`), since a
     trailing `#` run is a closing sequence.
   - A single newline inside a block is kept. Obsidian shows it as a line break by default
     ("Strict line breaks" off), which is how Utopia shows it. A strict CommonMark
     renderer joins the lines with a space. A trailing two spaces or `\` would force the
     break everywhere, but editors strip the first and Obsidian shows the second.
   - An empty block that is not a to-do and carries no anchor is left out, and its
     children take its place. A bare `-` line under paragraph text is a setext heading
     underline in CommonMark, so an empty list item would turn its parent into an H2. A
     line made only of `-` inside a block's text is escaped for the same reason.
4. **The file name is the title**, at the vault root, with no `# Title` line. `sanitize`
   turns every character Obsidian refuses in a file name or that breaks a link
   (`* " \ / < > : | ? # ^ [ ]`, and control characters) into `-`. It also drops leading
   dots and trailing dots and spaces, and caps the name at 120 characters. A daily page is
   `YYYY-MM-DD.md`, which is Obsidian's Daily notes default format and folder. Daily pages
   claim their names before other pages, so a page whose sanitized title is a date gets
   the ` (2)`. Names are compared without case, as macOS and Obsidian compare them.
   YAML frontmatter is written only when there is something to say: `aliases` holds the
   page's aliases, plus the real title when the file name had to differ from it. Values
   are double-quoted YAML strings. A daily page does not list its display title: the date
   is its identity (rule 6).
5. **Every link that resolves in Utopia resolves in the vault.** Targets come from the
   store's resolutions (rule 3, §10.3.1), not from a second resolver.
   `Store::export_snapshot` reads `SELECT DISTINCT dst_title_key, dst_page_id FROM ref`
   once, and a link's target is `normalize_title(text)` looked up in that map. Obsidian
   matches a link to a file name and does not follow `aliases`. So a link whose text is
   not byte-equal to its file name is written `[[file|text]]`. That covers an alias, a
   sanitized title, a clash, a different case or spacing, and every link to a day
   (`[[2026-11-30|November 30th, 2026]]`). A link Utopia leaves unresolved keeps its text.
   It becomes the day's file name when it parses as a date, so a click in Obsidian
   creates the right daily note, and otherwise its sanitized text, with the original as
   the display text. If that name is already a file in the vault and the file is not the
   page the link names (same title key, or same day), it gets the first free ` (n)`, so
   an unresolved link never lands on another page (`[[Q&A:]]` beside a page
   `Q&A*` → `[[Q&A- (2)|Q&A:]]`). A `!` right before any link becomes `\!`, so it is
   not read as Obsidian's embed syntax (`Done![[Page]]` is a `!` and a link in Utopia). A missing `ref` row, for example a damaged index, makes a resolved
   link fall back to those rules, and the file it lands on is the page whose title key or
   day matches. That is right for every link whose text is its title.
   The page text itself still comes from the shards, so §15.3 holds for the content.
6. **Tags.** A `#tag` stays a tag when Obsidian accepts it: tag characters with at least
   one non-digit. `#[[x]]` is the same edge as `#x` (FR-2.15), so it is written `#x`
   when `x` is a valid tag. `#[[Multi Word]]` and `#2026` become `[[…]]` links, and so does a
   tag directly followed by a tag character or `/` (`#[[beta]]s`, `#beta/x`), which
   Obsidian would read as a different tag (`betas`, the nested `beta/x`). This is a
   trade-off. In Utopia a tag is a page link. In Obsidian `#tag` is a tag, which the tag
   pane and search find, but it is not a link: the note `beta.md` does not list `#beta`
   among its backlinks.
7. **Block references.** `((id))` becomes `[[File#^id|label]]`. The label is the
   referenced block's first non-blank line as plain text, at most 80 characters, without
   `[ ] | # ^`, so the line reads as it does in Utopia. `{{embed: ((id))}}` becomes
   `![[File#^id]]`. Only blocks that something references get an anchor. The anchor goes
   at the end of the block's own text: on a list item it goes on the item's line, before
   its children. A quote or a code block gets it on its own line after a blank line,
   which is where Obsidian reads it for those blocks. In a list a code block gets it on
   the line after the fence. Obsidian takes only letters, digits and `-` in a block id,
   so other characters (Roam uids carry `_`) become `-`, with `-2`, `-3` on a collision.
   A reference to a deleted or missing block stays `((id))` as text, and so does a
   reference to a block whose text is blank: an anchor on an empty line would name the
   block before it. Code blocks and inline code are never rewritten: they have no `ref`
   rows, and their text is code. An embed shows the block only: `![[File#^id]]` of a
   paragraph does not bring its child list, which Utopia's embed shows.
8. **Attachments** are copied to `attachments/` under a readable name. The name is the
   attachment row's name, else the name in the markup, else the first 12 characters of
   the hash. The extension comes from the name (1 to 5 letters and digits, at least one
   letter, so `Report 2.0` has none), else from the sniffed bytes (PNG, JPEG, GIF, WebP,
   PDF). The extension is split off before the stem is sanitized and cut to 120
   characters, so a long name keeps it. The name is sanitized like a page title, so `../x` cannot leave the
   folder, and two files with one name get ` (2)`. They are linked with Obsidian
   wikilinks, because a path with spaces breaks a Markdown `](…)` link unless it is
   encoded. `![…](blob:)` and `{{pdf: …}}` become `![[attachments/x]]`, which embeds the
   image or the PDF viewer. A file link becomes `[[attachments/x|name]]`. A
   `{{highlight: …}}` becomes `[[attachments/x.pdf#page=N|p. N]]`, which opens the PDF at
   that page. The highlight's rectangles are not drawn; they stay in `graph.json`.
9. **Attributes** stay `key:: value`, which Dataview reads. **Queries** have no Obsidian
   form, so their text is kept; a `[[link]]` inside is rewritten like any other. A
   Dataview query is a different language, and a translated one could silently mean
   something else. `^^highlight^^` becomes `==highlight==`. Bold, italic, strike, inline
   code, Markdown links and bare URLs are already Obsidian syntax and pass through.

There is no format flag and the old page format is not kept: `page_to_markdown` had no
other caller and is gone. The outline format, `graph.json` and `graph.opml` are unchanged.

## Consequences

- The vault opens and reads like notes in Obsidian, and a reader of the raw files sees
  prose instead of a 2-space outline. Hierarchy under headings shows as sections. Under
  other blocks it shows as lists.
- `import-markdown` reads this format back (ADR 0021). When this decision was made no
  importer could, and the round trip then changed the export in the ways listed below.
- The cost is one more pass. `Vault::new` walks every live block once: it parses refs,
  finds blob markup and records anchors. Then each block is parsed once more while it is
  written. A link costs one `normalize_title` and two hash lookups, with no query per link.
  In a debug build a synthetic 100,000-block snapshot (1,000 pages, a page link, a tag and
  a block reference on every block) writes Markdown, JSON and OPML in 2.4 s. The G4 budget
  is 10 s in release, and `xtask bench` still times "Export Markdown + JSON, 100k blocks".
- Not verified in Obsidian itself (it is not installed where this was built). These are
  checked against CommonMark (markdown-it) and Obsidian's documented syntax only:
  - `^id` at the end of a heading, and on the last line of a multi-line heading nested in
    a list;
  - `* [ ]` as a task, and `1)` lists;
  - `#page=N` on a wikilink to a PDF;
  - the separate-line `^id` for quotes and code, including `> q\n\n^id` directly
    followed by the quote's child list with no blank line;
  - `text ^id` directly followed by the paragraph's child list;
  - `- > quoted ^id`, and a nested code block's `^id` on the line after its fence;
  - `\![[Page]]` read as text plus a link (CommonMark says so);
  - a block `%%draft%%` (an Obsidian comment) or a line `$$` (a math block) is written as
    is and may hide text;
  - an attachment named `notes.md` becomes a note at `attachments/notes.md`, and an
    unresolved `[[notes]]` may land on it; a page titled `cat.png` beside an attachment
    `cat.png` may do the same;
  - an empty to-do is `- [ ]` with nothing after it, which may show as text rather than
    a checkbox.
- **Changes for the round trip** (2026-12-23, ADR 0021 MI-7). Each one is a case where an
  export, an import and a second export gave different files, or where the first export
  said something the graph did not:
  1. The later lines of a multi-line heading are a separate paragraph, after a blank line.
     Right under the heading they read as that paragraph anyway. They also get the escape
     for a label that is opened on one line and closed on a later one.
  2. Two or more blank lines inside a top-level block become one. Markdown gives them no
     more meaning than one.
  3. In a top-level block with a blank line inside, the `^id` goes on the first paragraph,
     so the id names the start of the block and not its end.
  4. A line that ends in ` ^word`, or is only `^word`, gets a backslash (`area in m \^2`),
     so text is never read as a block id.
  5. When a page's first alias would be read as the page's real title (it makes the same
     file name), the title is written before it in `aliases`.
  6. An attachment whose bytes are not on this device keeps its `blob:` markup. A link to
     a file that is not in the folder said that it was.
  7. A file name is cut at 120 characters before the last dots and spaces are removed, so
     a name that is sanitized twice does not change.
  8. The label of a reference to a block with an image or a PDF uses the attachment's file
     name, which is the name the import knows.
- Known gaps: inline HTML in the middle of a line is rendered by Obsidian (only a line
  that starts an HTML block is escaped). A `|` or `]` inside a link's display text is
  written as is. `==` in a block's text becomes a highlight. Collapse state is not
  exported (it is local UI state, rule 9). A file name is cut at 120 characters, not
  bytes, so a title of about 86 or more CJK characters passes the 255-byte file-name
  limit and the export stops with an error; this is the same on `main`.
