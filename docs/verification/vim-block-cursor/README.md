# Verification shots: Vim block cursor (solid, fading)

Captured with `UTOPIA_SHOT_SCRIPT` and `UTOPIA_APPEARANCE=light|dark` against a scratch graph:
`cargo run -p xtask -- seed-page-view`, plus three blocks added to today's note with
`utopia capture`, and `"vim": true` in a scratch `UTOPIA_CONFIG_DIR`. Cropped and downscaled; the narrow-letter shots are zoomed crops around the cell. `light-letter`, `light-wrap-next`, `light-cjk`, `light-emoji`, `light-empty`, the fade frames and the smooth-caret shot sit on graphemes wider than 8 px (`h`, `p`, `日`, an emoji, `T`), so the old minimum width never applied to them.

| Shot | What it proves |
|---|---|
| `light-letter.png`, `dark-letter.png` | Solid `--link` cell with no border on `h`. The glyph is redrawn in `--paper`, with clean edges and no dark fringe from the ink glyph under it. |
| `light-heading.png`, `dark-heading.png` | The H1 `i` of "Big heading" (review 2, H1): the cell is exactly the `i`'s advance and the `g` after it is whole; the bold, larger glyph lines up with the line's own. |
| `light-wrap-next.png`, `dark-wrap-next.png` | Cursor on `p`, the first grapheme of the second visual row: the cell sits on `p` at full width. Before the fix, gpui placed it at the end of the row above, where the overlay drew a white `p` that is not there. |
| `light-emoji.png`, `dark-emoji.png` | Emoji: the cell sits behind it and the emoji keeps its colours. |
| `light-cjk.png` | A wide CJK grapheme (`日`, a font-fallback run): full-width cell, glyph in `--paper`. |
| `light-empty.png`, `dark-empty.png` | Empty block (after review M1): the cell sits on the placeholder's first letter, redrawn in `--paper`. |
| `light-link-text.png`, `dark-link-text.png` | Review M1 and review 2 H1: the cursor on the `i` of `[[Linked page]]`. The `--link` letter is redrawn in `--paper` and readable; the cell ends where the `n` starts, and the `n` is whole. |
| `light-f.png`, `dark-f.png` | The first `f` of "office" (review 2, H1; replaces `light-overhang-clipped.png`, whose caption read the second `f`, partly covered by the 8 px cell, as the first `f`'s hook). The cell is the `f`'s advance, the redrawn glyph is clipped to it, and the second `f` is whole. The system font formed no `ffi` ligature: each `f` is its own glyph. |
| `light-will-i.png`, `dark-will-i.png` | Review 2, H1: the cursor on the `i` of "will". The cell is the `i`'s advance; both `l`s are whole. With the old 8 px floor the first `l` was covered. |
| `light-space.png`, `dark-space.png` | Review 2, H1: the cursor on the space after "will". The cell is the space's advance and ends where the `i` of "it" starts. |
| `light-linebreak.png` | The empty middle line of a block with two soft line breaks: min-width cell. |
| `light-smooth-caret-letter.png` | With `"smooth_caret": true`, the cell settles and the glyph overlay draws (white `h`). |
| `light-fade-*.png`, `dark-fade-*.png` | One keystroke, then a burst of shots across the blink cycles. Each frame was sampled at a pixel of the cell (RGB), against solid and paper. Light (re-taken on the final build): solid (45,84,199); `high` (94,125,213) ≈ 0.77; `mid` (148,170,227) ≈ 0.51; `low` (235,239,250) ≈ 0.10. Dark: solid (121,154,233); `high` (103,130,192) ≈ 0.81; `mid` (64,77,106) ≈ 0.40. Fill and letter fade together, and the letter stays registered on the line's glyph. |

A screenshot cannot show that the fade is smooth. The ramps' shape is pinned by the unit tests in
`crates/utopia-ui/src/field/cursor_blink.rs`.
