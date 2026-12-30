# Architecture decision records

An ADR records one decision about the code that is not obvious from the code: what was
chosen, why, and what it costs. Since ADR 0001 the code carries no comments, so this folder
is where the "why" lives. Cite an ADR from a test name, a commit or a PR, not from the code.

| ADR | Decision |
|---|---|
| [0001](0001-no-code-comments.md) | No code comments; a ratchet enforces it |
| [0002](0002-identity-and-titles.md) | Identity, title normalization and clocks |
| [0003](0003-daily-dates.md) | Daily-page dates refuse to guess |
| [0004](0004-commands-and-undo.md) | Invertible commands, one global undo stack |
| [0005](0005-reference-page-tree.md) | `PageState` is the CRDT-free reference semantics |
| [0006](0006-inline-grammar-and-markup.md) | Inline grammar, attachments and queries are plain text |
| [0007](0007-outline-planners.md) | Outline edits are planners; depth is refused, not clamped |
| [0008](0008-graph-layout.md) | Deterministic force-directed graph layout |
| [0009](0009-crdt-boundary.md) | The Loro boundary: one shard per page, waiting changes kept |
| [0010](0010-wire-format-v1.md) | Sync wire format v1 |
| [0011](0011-plugin-sandbox.md) | WASM plugin sandbox and its run result |
| [0012](0012-dev-tooling.md) | Benchmarks, screenshots, the icon and the mobile check |
| [0013](0013-vim-mode.md) | Vim mode: a pure grammar, state beside the session, one interceptor |
| [0014](0014-standalone-cli-and-linux-credentials.md) | A standalone `ut` binary, and sync credentials in a file on Linux |
| [0015](0015-typed-dates-on-the-phone.md) | Typed dates on the phone mean the day the chip was tapped |
| [0016](0016-obsidian-vault-export.md) | The Markdown export is an Obsidian vault, written as documents |
| [0017](0017-property-icons-on-a-config-page.md) | Property icon choices live on a `config/properties` page; icon names are frozen |
| [0018](0018-opened-blocks-on-the-phone.md) | An opened block on the phone: its own draft, one compose area, and taps that links win |
| [0019](0019-linked-references-edited-in-place.md) | Linked References are edited in place: Enter makes a child, the right sidebar keeps click-to-open |
| [0020](0020-no-depth-ceiling-outside-drag-and-drop.md) | Only drag-and-drop refuses depth > 12; iOS Connect needs a URL and a graph id; the MCP outline keeps kinds, can empty a block, and caps at 5,000 blocks |
| [0021](0021-markdown-import.md) | Markdown import reads the `.md` files, as the inverse of the export |
| [0022](0022-block-editor-on-the-phone.md) | The phone edits blocks: whole-page edits, merged text, and `due::` deadlines |
| [0023](0023-phone-link-panel.md) | The phone completes page links in the line, on a small Metal glass panel | `mobile/ios/UtopiaMobile/Redesign/LinkPanel`, `crates/utopia-core/src/complete.rs` |
| [0024](0024-sparkle-auto-updates.md) | Sparkle 2 auto-updates, loaded at run time from a pinned prebuilt framework |

To add one: copy the shape of an existing file (Status, Context, Decision, Consequences),
take the next number, and add a row here.
