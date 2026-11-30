# Verification shots: Vim block cursor (solid, fading)

Captured with `UTOPIA_SHOT_SCRIPT` and `UTOPIA_APPEARANCE=light` against a scratch graph:
`cargo run -p xtask -- seed-page-view` plus three blocks added to today's note with
`utopia capture`, `"vim": true` in a scratch `UTOPIA_CONFIG_DIR`. Cropped to the outline and
downscaled. Light theme only; see "Not captured" below.

| Shot | What it proves |
|---|---|
| `light-letter.png` | Solid `--link` cell with no border on `h`; the glyph is redrawn in `--paper`, with crisp edges and no dark fringe from the ink glyph under it. |
| `light-heading.png` | The same on an H1 (`i` of "Big heading"): bold font and larger size line up with the line's own glyph. |
| `light-wrap-space.png` | Cursor on the space that ends the first visual row: min-width cell after "wrap". |
| `light-wrap-next.png` | Cursor on `p`, the first grapheme of the second visual row: the cell sits on `p` at full width. Before the fix gpui placed it at the end of the row above, where the overlay drew a white `p` that is not there. |
| `light-emoji.png` | Emoji: the cell goes behind it and the emoji keeps its colours. |
| `light-cjk.png` | A wide CJK grapheme (`日`, font fallback run): full-width cell, glyph in `--paper`. |
| `light-empty.png` | Empty block: min-width cell at the start; the placeholder's first letter shows through in `--muted` (quad under the text). |
| `light-linebreak.png` | Empty middle line of a block with two soft line breaks: min-width cell. |

## Not captured

- **Dark theme** and **mid-fade frames.** In an earlier run, a ladder of shots after a
  keystroke caught two mid-fade frames, sampled at the cell as RGB (221,228,246) (≈0.16
  opacity) and (72,107,207) (≈0.87): the letter fades with the cell and stays registered.
  Those PNGs were deleted to free disk. The later runs could not show a fade: the Mac's
  screen was locked (`loginwindow` frontmost), so the window was never active and the cursor
  correctly stayed solid and steady. The dark run was then stopped because the disk fell under
  the coordinator's 700 MB floor.
