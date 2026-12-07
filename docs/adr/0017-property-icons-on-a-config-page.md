# 0017. Property icon choices live on a `config/properties` page

Status: Accepted (2026-12-07). Source: `crates/utopia-core/src/property.rs`,
`crates/utopia-store/src/extras.rs` (`set_property_icon`, `property_icon_choices`),
`crates/utopia-ui/src/page_view.rs` (PRD §9.2.3 PI-1 to PI-4; DESIGN.md §3.8; rules 1, 5, 9).

## Context

The properties bar drew an icon only for `status`, `aliases` and a single page link. The
owner asked for an icon on every property, picked automatically (a person before `author`
in the book template), the way Obsidian shows a property's type, and configurable.

Obsidian keeps one type per property name for the whole vault in `.obsidian/types.json`,
and changes it from the icon. A choice in Utopia has to live somewhere too. There were
three places:

1. `settings.json`: local, never synced (rule 9). The Mac and the phone would disagree on
   the same graph, and a choice would not survive moving to a new machine.
2. A new SQLite table or a field in a graph-level CRDT document: synced, but a schema
   migration, a second write path beside `Command` (rule 1), and no way to see or edit the
   choices without the UI.
3. An ordinary page whose blocks are `key:: icon-name` attributes.

## Decision

- **Choices are blocks on the page titled `config/properties`**, one `key:: icon-name`
  root block per key. It is a normal page: written through `Store::execute` (one undo
  step per choice), synced, exported, searchable and editable by hand. No schema change.
- The first choice creates the page. Choosing an icon for a listed key rewrites that
  block's value in place, so its id and history are kept. Automatic tombstones the block
  (rule 5); with no page, Automatic writes nothing.
- **A key's first live block wins.** Two devices that each add the same key produce two
  blocks after a merge; the reader takes the first, and the next choice for that key
  tombstones the rest. Keys compare after `normalize_property_key` (lowercase, `_`/`-`/
  whitespace runs as one space), so `Due date`, `due_date` and `due-date` share one choice.
- Lines that are not an attribute, code blocks, and unknown icon names are ignored by the
  reader and never rewritten, so notes on the page survive.
- **Icon names are frozen** (PI-4): they are stored data now, synced to devices that may run
  an older build. A name may be added; an old build reads an unknown name as "no choice"
  and shows the automatic icon. The names are Utopia's own (`organization`, `place`), not
  Lucide's file names, so the drawing can change without touching graphs.
- The page view reads the choices whenever it rebuilds its rows, and rebuilds at once when
  a change touches the `config/properties` page it knows. A view that has not seen the page
  yet (it was just created, here or by sync) picks it up on the next `IndexUpdated`, which
  rebuilds every active view.

- **The page is hidden from the places that list notes** (PI-5): the sidebar's lists,
  Quick jump and `[[` completion, full-text search, query results, unlinked references and
  the graph. The rule is one list of reserved titles
  (`utopia_core::property::HIDDEN_PAGE_TITLES`) and one SQL condition on `title_key`
  (`visible_page_sql`), so every listing applies the same test. A query starting with
  `config/` reveals it, so it stays reachable for hand edits without a new navigation
  surface. Export, sync, `doctor` and `list_pages` (the API's and MCP's page list) are not
  filtered: hiding is about what reads as a note, never about what is kept.

## Consequences

- The page is still an ordinary page underneath: an `[[link]]` written on it by hand counts
  as a linked reference on its target, and an MCP agent's `list_pages` sees it.
- Renaming the page loses the choices (the reader looks it up by title); renaming it back
  restores them.
- The iPhone app does not draw property icons yet; it can read the same page through the
  core when it does.
