# 0023. The phone completes page links in the line, on a small Metal glass panel

Status: Accepted (2026-12-25). Source: `crates/utopia-core/src/complete.rs`,
`crates/utopia-ffi/src/editor_text.rs`, `mobile/ios/UtopiaMobile/Redesign/LinkTyping.swift`,
`mobile/ios/UtopiaMobile/Redesign/LinkPanel` (PRD FR-2.17; ios-prd C1, §4.6, AC-4.5 to AC-4.7).

## Context

Typing `[[` on the phone opened a sheet with its own search field, so the reader had to stop
typing in the line. The owner asked for the way Craft does it: a floating glass list at the
caret, drawn with Metal, in our own contained code.

## Decision

- **The query stays in the line.** `editor_complete` finds the open `[[`, `#[[` or `#` at the
  caret with the same core function as the Mac editor. Return takes the first page for an open
  bracket that has a query. This replaces the picker sheet of AC-4.7.
- **Metal draws only the glass.** `LinkPanel` is one SwiftUI view that goes over a scroll
  view. The rows are SwiftUI, for VoiceOver, Dynamic Type and scrolling. The shader draws the
  shape, blur, edge refraction, rim and contact shade.
- **The backdrop is a picture of the scroll view.** An app cannot read the pixels behind a
  Metal layer. `GlassSurface` draws the list into a texture when the caret line moves or the
  list scrolls, 20 times a second at most, and not for a letter typed on the same line.
- **SwiftUI springs drive the shader.** The opening and the height are animated values that
  each redraw the layer, so an idle panel draws nothing. Reduce Motion removes the movement;
  Reduce Transparency and Increase Contrast make the panel solid.
- **The shader is Swift text, compiled on the phone** when an editor appears. The Metal
  toolchain is not necessary to build (the root `AGENTS.md` has the same rule for GPUI), and
  `xtask mobile`, which compiles only Swift, builds it. If it does not compile, the panel uses
  the system `glassEffect`.

## Consequences

- The system glass follows what is behind it at each frame with no picture. Ours can be up to
  50 ms late during a scroll. In exchange we own the shape: the panel grows from a drop at
  the caret.
- In a debug build on the simulator one picture took 13 ms (median) and one draw 0.4 ms. It
  was not measured on an iPhone.
- While the panel is open, a display link reads the caret position. It stops with the panel.
- `docs/ios-prd.md` §4.6 and AC-4.7 still describe the sheet. The owner changes them (C8).
