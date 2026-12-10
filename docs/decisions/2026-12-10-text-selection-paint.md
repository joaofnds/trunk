# Code selections are the engine's own, drawn over each token's color

Status: decided (João, 2026-12-10, card #462 on the task board). The band
strength is a trade-off still open to João, under The trade-off below.

## The problem

Selecting code in a diff looked and behaved worse than in a code editor or on
GitHub. The selection's left edge stepped right where line numbers went from one
digit to two. A press right of a line's text started the selection on the line
above. The selection changed its look while macOS switched Spaces. Selected code
lost its syntax colors and turned white.

Each came from the page not holding the text it showed, or from a script drawing
over the engine's selection. `src/lib/text-selection.ts` hid WebKit's selection
and painted bands of its own from a model of the range, in the accent at full
strength, with the selected text forced to one color. The bands were laid out
from the script's own geometry, which did not match the engine's: the number
columns were not the width the row model counted, a code span stopped at its
last character, and whitespace drawn as glyphs was a pseudo-element with no
width. The commits from 7ed29bd4 to ae38f4d3 make the page hold exactly what it
draws. This record is about what the selection then looks like.

## The decision

The selection is WebKit's own, and nothing paints over it.

- The page shows exactly the drawn text, one UTF-16 unit for one, and each
  line ends in a break mark: a tab with `tab-size: 2000`, hidden from assistive
  tech, that the view's clip cuts at the code's right edge. A selection that
  covers a line's break fills the rest of the row, a blank line all the way
  across (7c40ea12, ae38f4d3).
- Copy reads the rows' source text, not the page (`src/lib/code-copy.ts`), so
  the glyphs, the break marks and rows the list has not mounted never reach the
  clipboard (c70f8ca0).
- `::selection` sets a translucent fill and no color, so each token keeps its
  own ink under it. WebKit darkens an opaque fill, which is the white-text look
  the painter had. The fill is `--color-selection`, the `--accent-lo` ramp step
  at 43%.
- While the window is in the background, the fill is `--color-selection-inactive`,
  `--fg-0` at 12%, the neutral grey a macOS text view turns to in a window that
  is not key. App.svelte already follows the native window's focus through
  Tauri, for the fetch pause, and sets `data-window-inactive` on the root from
  it. WebKit's own `::selection:window-inactive` would say this in one rule, but
  the CSS optimizer in the production build drops it with a warning, because
  CSS allows only user-action pseudo-classes after a pseudo-element. The dev
  server keeps it, so every test passed while the shipped app had no grey.
- In the split view a selection stays on the side it starts in. The two columns
  interleave row by row in the page, so a native range from one old line to
  another also covers the new lines between them. A press in a code cell names
  its side on the surface (`src/lib/selection-side.ts`), and `user-select: none`
  takes the other side's cells out of the selection, so WebKit neither paints
  them nor lets the drag land in them. A shift press or a secondary press keeps
  the side, since it extends or keeps the selection already there. Copy reads
  only the starting side whatever the page holds.
- Prose (comment bodies, the rendered markdown diff, commit messages) uses the
  same native selection and the same fill. The painter was the only thing that
  drew it differently.

## What the clients do

| Client | Selection over code | Source |
|---|---|---|
| VS Code, Dark+ | A fill under the token colors: `editor.selectionBackground` #264F78 on #1E1E1E (1.96:1), inactive #3A3D41 (1.53:1) | `src/vs/platform/theme/common/colors/editorColors.ts`, `extensions/theme-defaults/themes/dark_vs.json` in microsoft/vscode |
| Zed, One Dark | `#74ade83d` over `#282c33` (1.57:1) under the token colors | `assets/themes/one/one.json` in zed-industries/zed |
| GitHub, dark | Code view selection `rgba(56,139,253,0.4)` over `#0d1117` (1.87:1) under the token colors | https://primer.style/guides/react/theme-reference |
| Refined GitHub | Restricts a split diff's selection to the column it starts in, with a data attribute naming the side and `user-select` on the other | https://github.com/refined-github/refined-github/pull/3698 |
| react-diff-view | `optimizeSelection`: "user can only select code from either old or new side" in split mode | https://github.com/otakustay/react-diff-view/blob/master/README.md |

All three editors keep the token colors under the selection, and none forces the
text to one color. None of them holds the token ink to a contrast floor on the
selection: VS Code's Dark+ hues fall to 2.55 to 4.17:1 on its selection.

## The numbers

Measured by `scripts/contrast/re-audit-verify.mjs`, which `just contrast` runs
inside `just check`, over every line tint the selection can sit on (context,
added, deleted, selected, gutter-selected, both merge sides, a code fence) and
the prose surfaces:

- Every syntax hue and the plain diff text on the selection keep 4.5:1 (AA), in
  both states. The lowest is the stale excerpt's text at 4.50.
- The band against the line it sits on is at least 1.44:1 while the window is
  key (1.48 on a context line) and at least 1.27:1 in the background.
- The audit fails a fill that is opaque, a hue below 4.5:1 on it, or a band
  below 1.4 (key) or 1.25 (background).

## The trade-off

Trunk's band is fainter than VS Code's (1.96), GitHub's (1.87) and Zed's (1.57).
A stronger band darkens the token colors under it, and at GitHub's strength
several hues fall below 4.5:1, as VS Code's do. Trunk keeps the ink readable and
gives up some of the band's weight. The earlier 3:1 band floor (92a12f83) came
with the painter forcing the selected text to one color, the look this record
removes.

## Rejected

- Painting the selection from a model, the old `src/lib/text-selection.ts`:
  every place its geometry and the engine's disagreed was a visible defect, and
  it had to hide the engine's selection to draw its own.
- An opaque fill with the text forced to one color: the syntax colors are lost,
  and it was the white-text complaint.
- `::selection:window-inactive`: the production build drops it, under The
  decision above.

## Not verified

The test suite drives Playwright's WebKit and the app's own focus events, not a
real WKWebView window losing key status. How the grey looks when the window
really goes to the background, and what a Space switch does to the window's
focus, have not been observed in the built app.
