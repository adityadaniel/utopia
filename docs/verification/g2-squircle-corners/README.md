# G2 continuous squircle corners

Captured from the real window (`UTOPIA_SHOT_SCRIPT`, 2x Retina, 2560x1640) against a freshly
seeded `xtask seed-panes` graph with `view_mode: panes`, `UTOPIA_APPEARANCE=light|dark`.
Before: `main` (gpui 0.2.2, circular corners). After: gpui fork branch `utopia/g2-squircle`
(commit `0299fed`, based on `utopia/shadow-dither`, so the shadow dither is in the after
shots too).

Each `*-before-after.png` sheet has before on the left and after on the right, cropped from
the 2x capture and enlarged with nearest-neighbour.

- `panes-light-before.png`, `panes-light-after.png`, `panes-dark-before.png`,
  `panes-dark-after.png`: the pane stack in both themes.
- `corner-card-light-before-after.png`, `corner-card-dark-before-after.png`: the Linked
  references card corner (`RADIUS_PANEL` 10) and its `theme::card` shadow.
- `corner-shadow-light-before-after.png`, `corner-shadow-dark-before-after.png`: the front
  pane's top-left corner and the `float_shadow` it casts on the pane below.
- `corner-pane-bottom-light-before-after.png`: the front pane's bottom-left corner.
- `native-continuous-12-corner-2x.png`: a native `CALayer` with `cornerRadius = 12`,
  `cornerCurve = .continuous`, captured at 2x by a small AppKit program.

The native `.continuous` corner boundary and the ported SDF boundary match within 0.17
device px (mean 0.05 px) across rows 1–36 of the 24 px-radius 2x corner.
