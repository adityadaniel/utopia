# Chrome jig

A small GPUI app to choose the look of the Mac window before the real app changes. It lives in `crates/utopia-ui/examples/chrome_jig` and uses the real tokens and icons. Its notes are fixed sample text, and it opens no graph.

Run it with `make jig`. One window shows the preview, the other one holds the controls. "Copy these values" puts the current choice on the clipboard: first what differs from the preset, then every value. "Reset" goes back to the preset. `JIG_SHOT=<folder>` takes the pictures in `docs/verification/feat-craft-jig` and quits. `JIG_ONLY=<name,name>` takes only those, and `JIG_OWN=1` takes the jig's own window without the rest of the screen.

## What you can change

- **Icons:** the icons of Search, Daily Notes and Tasks off, gray or in color (page rows have no icon); an icon next to the page title, on or off.
- **Panes:** one to six open pages. In the Card layout the panes are stacked cards, cut cards (each card ends where the next one starts) or one card with lines. The two buttons in the top bar and the × of a pane do the same as in the app.
- **Stacked cards:** the pages stand edge to edge, and each page floats above the page before it, with a soft shadow on that page. Scroll sideways and a page slides over the page before it. A covered page leaves a strip at the left edge with its title turned sideways. A page that does not fit yet waits as a strip at the right edge, above the page before it. A click on a strip slides its page into view. The sliders set the shadow and its size, how much darker a covered card gets, how far it steps back, the width of the strip and the width of a card.
- **Window:** flat or card, material, color, strength, card inset, corner and shadow.
- **Sidebar:** calendar, width, row height and row corner.
- **Page:** text size, title size, page width, density, indent, and the hover and editing states.

The pages hold the block kinds of DESIGN.md §3: links, tags, to-dos, headings, numbers, a quote, code, a file, properties, a folded block, linked references and empty days. The text, the code colors and the checkbox come from the app's own code. The rest is drawn again for the jig.

## What the prototype shows (macOS 27.0.1, GPUI 0.2.2)

- **A native material works under GPUI.** The window is `Transparent`, and an `NSVisualEffectView` goes below GPUI's view. The sidebar takes the color of the wallpaper, and an opaque page on top stays plain.
- **GPUI's own `Blurred` background does not blur here.** Hard edges of the wallpaper stay visible. GPUI removes filters from the effect view, which is the probable cause, but this is not proven.
- **Liquid Glass (`NSGlassEffectView`) draws, but it lets too much color through** for a sidebar with text.
- **A popover with its own material needs its own window.** GPUI cannot blur content inside one window.
- **The traffic lights move back to the system position** after the window's appearance changes. The jig puts them back.
- **An empty `NSToolbar` does not change the window's corners.**

## Text contrast in the sidebar

The lowest contrast on the empty part of the sidebar, over the blue test wallpaper. The rule in DESIGN.md §2.1 is 4.5 or more.

| Style | `--ink` | `--ink-3` | `--muted` |
|---|---|---|---|
| Today, light / dark | 15.9 / 14.9 | 6.7 / 7.1 | 4.9 / 5.6 |
| Craft, light / dark | 12.8 / 9.6 | 5.4 / 4.6 | 3.9 / 3.6 |
| Things, light / dark | 13.0 / 9.8 | 5.5 / 4.7 | 4.0 / 3.6 |
| Glass, light / dark | 8.6 / 5.0 | 3.6 / 2.4 | 2.6 / 1.9 |
| GPUI blur, light | 5.3 | 2.2 | 1.6 |

So `--muted` cannot be used on a translucent sidebar, and a selected row needs its own check.

## If this goes into the app

DESIGN.md §2.4 has no shadows, and §1 keeps color for links. The Craft style adds a soft shadow under the page and colored icons, so both rules must change first.
