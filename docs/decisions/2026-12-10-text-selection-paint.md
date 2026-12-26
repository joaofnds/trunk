# Code selections are the engine's own, drawn over each token's color

Status: decided (João, 2026-12-10, card #462 on the task board), the band
strength included, under The trade-off below.

## The problem

Selecting code in a diff looked and behaved worse than in a code editor or on
GitHub. The selection's left edge stepped right where line numbers went from one
digit to two. A press right of a line's text started the selection on the line
above. The selection changed its look while macOS switched Spaces. Selected code
lost its syntax colors and turned white.

Each came from the page not holding the text it showed, or from a script drawing
over the engine's selection. `src/lib/text-selection.ts` hid WebKit's selection
and painted bands of its own from a model of the range: the accent mixed 62%
into the background at 99% strength, with the selected text forced to the
strong text color and 8% of its syntax hue. When the window lost focus it
switched to a style of its own, a 31% band with a rule under each line, which is
the look that came and went while macOS switched Spaces. The bands were laid out
from the script's own geometry, which did not match the engine's: the number
columns were not the width the row model counted, a code span stopped at its
last character, and whitespace drawn as glyphs was a pseudo-element with no
width. The commits from 7ed29bd4 to ae38f4d3, and the fixes after them, make the
page hold exactly what it draws. This record is about what the selection then
looks like.

## The decision

The selection is WebKit's own, and nothing paints over it.

- The page shows exactly the drawn text, one UTF-16 unit for one, and each
  line ends in a break mark: a tab, hidden from assistive tech, whose tab stop
  is the larger of 2000 columns and the surface's widest line plus one
  (`src/lib/diff/line-end.ts`, read through `--code-tab-stop`), so that the view's
  clip cuts it at the code's right edge. A selection that covers a line's break
  fills the rest of the row, a blank line all the way across (7c40ea12,
  ae38f4d3, 248dc43b).
- A selection holds either code, on one side of one surface, or prose, and never
  both (`src/lib/diff/code-selection.ts`). The last press in text decides which,
  and `user-select: none` takes everything else out of the selection, so WebKit
  neither paints it nor lets the drag land in it. Prose is every element that
  carries `data-prose`. A press in a control leaves the selection where it is.
- A selection of code copies the rows' source text from the model, not the page
  (`src/lib/diff/code-copy.ts`, c70f8ca0). The glyphs and break marks stay off
  the clipboard, and rows the list has not mounted between the two ends are
  copied too. A selection of prose is the page's own copy.
- Select All takes the whole of the code the last press was in, or the prose
  where it was elsewhere. A list draws its first and last lines before Select All
  runs (`src/lib/diff/held-rows.svelte.ts`), since the engine selects only what
  is on the page.
- The list keeps the rows that hold a selection's two ends mounted while it
  scrolls, since the engine drops a selection whose end node leaves the page
  (`mountedRuns` in `src/lib/virtual-window.ts`, ce53ced2), in the diff and in
  the merge editor.
- `::selection` sets a translucent fill and no color, so each token keeps its
  own ink under it. The fill is `--color-selection`, the `--accent-lo` ramp step
  at 43%. It stays translucent because the painter's CSS recorded that WebKit
  darkens an opaque native selection fill. This work did not re-test that.
- While the window is in the background, the fill is `--color-selection-inactive`,
  `--fg-0` at 12%, the neutral grey a macOS text view turns to in a window that
  is not key. Only the fill changes. The band keeps its shape, where the
  painter's inactive style also drew a rule under each line. App.svelte already follows the native window's focus through
  Tauri, for the fetch pause, and sets `data-window-inactive` on the root from
  it. WebKit's own `::selection:window-inactive` would say this in one rule, but
  the CSS optimizer in the production build drops it with a warning, because
  CSS allows only user-action pseudo-classes after a pseudo-element. The dev
  server keeps it, so every test passed while the shipped app had no grey.
- In the split view a selection stays on the side it starts in. The two columns
  interleave row by row in the page, so a native range from one old line to
  another also covers the new lines between them. A press in a code cell names
  its side on the surface, and only that side's cells can be selected. A shift
  press, a secondary press and a control press in code keep the side, since the
  first extends the selection already there and the other two open the context
  menu over it (f614dd6d).
- Each code cell starts with an empty inline box one line tall and aligned to
  the line's top (`[data-code-line]::before` in `src/lib/diff/code-selection.css`),
  so a selection over several rows fills each row and meets the next with no gap. The system
  WebKit the app runs in paints a line's selection from the top of the line's
  boxes to their bottom, and text is only as tall as its font, 14px of the
  18px row, which left a 4px gap between selected rows. An inline box counts
  at its full height in that measure, and the empty one draws nothing. WebKit
  26d81a109e (https://bugs.webkit.org/show_bug.cgi?id=328653) makes adjacent
  lines share their selection boundary, and Playwright's WebKit already has it,
  so the visual suite cannot show the gap. Its test checks that every line has
  the box instead.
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
| GitHub Desktop | Lets code be selected only while the diff has the focus. Select All then takes the diff alone and copies its lines from the model | `app/styles/ui/_side-by-side-diff.scss`, and `onSelectAll` and `onCutOrCopy` in `app/src/ui/diff/side-by-side-diff.tsx`, in desktop/desktop |
| react-diff-view | `optimizeSelection`: "user can only select code from either old or new side" in split mode | https://github.com/otakustay/react-diff-view/blob/master/README.md |

All three editors keep the token colors under the selection, and none forces the
text to one color. None of them holds the token ink to a contrast floor on the
selection: VS Code's Dark+ hues fall to 2.55 to 4.17:1 on its selection.

## The numbers

Measured by `just contrast`, which `just check` runs, over every line tint the
selection can sit on (context, added, deleted, selected, both merge sides, a code
fence) and the prose surfaces:

- Every syntax hue and the plain diff text on the selection keep 4.5:1 (AA), in
  both states. The lowest is the stale excerpt's text at 4.50.
- The band against the line it sits on is at least 1.44:1 while the window is
  key (1.48 on a context line) and at least 1.27:1 in the background.
- The audit fails a hue below 4.5:1 on the fill, or a band below 1.4 (key) or
  1.25 (background), and `scripts/contrast/palette.test.ts` a fill that is opaque.

## The trade-off

Trunk's band is fainter than VS Code's (1.96), GitHub's (1.87) and Zed's (1.57).
A stronger band darkens the token colors under it, and at GitHub's strength
several hues fall below 4.5:1, as VS Code's do. Trunk keeps the ink readable and
gives up some of the band's weight. João kept this band over GitHub's when shown
both (2026-12-10).

The earlier floor held the band to 3:1 against its line (92a12f83), WCAG 1.4.11's
target for non-text contrast. The band now sits below it, at 1.44 while the
window is key and 1.27 in the background. No translucent `--accent-lo` fill
reaches 3:1 on these lines while the syntax hues it keeps stay at 4.5:1, so the
floor and the token colors cannot both hold. The old floor held only because the
painter forced the selected text to one color, the look this record removes.

## Rejected

- Painting the selection from a model, the old `src/lib/text-selection.ts`:
  every place its geometry and the engine's disagreed was a visible defect, and
  it had to hide the engine's selection to draw its own.
- An opaque fill with the text forced to one color: the syntax colors are lost,
  and it was the white-text complaint.
- `::selection:window-inactive`: the production build drops it, under The
  decision above.

## Not verified

The gap fix rests on WebKit's source and on a test that checks every line has
the box. No instrument here shows a WKWebView's selection paint: the drive
route's snapshot leaves the selection out, and Playwright's WebKit never had the
gap. That the box closes the gap in the built app has not been observed, nor
whether macOS 13.3's WebKit, the oldest the app supports, measures the line the
same way. The box sits on a row's first line only, so with word wrap on, the
lines a long row wraps onto would still leave the gap in that WebKit. This
follows from the same source and has not been seen.

The test suite drives Playwright's WebKit and the app's own focus events, not a
real WKWebView window losing key status. How the grey looks when the window
really goes to the background, and what a Space switch does to the window's
focus, have not been observed in the built app.

The visual suite serves the app through Vite's dev server, which does not
minify CSS, so a selector the production build's minifier drops still passes
every test, as `::selection:window-inactive` did. No check reads the built CSS.
