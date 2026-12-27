# Code draws its own selection, and WebKit keeps only the choosing

Status: decided (João, 2026-12-27, who asked for selection to be made right from
first principles). It replaces how
[2026-12-10-text-selection-paint.md](2026-12-10-text-selection-paint.md) paints
code. The rest of that record stands.

## Selected lines had gaps that came and went with the drag

Dragging a selection up from a line and back could leave dark strips above and
below it. The same selection, reached another way, had none.

WebKit measures a line's selection from the text on it, and text is shorter than
its row, 14px of 18px in JetBrains Mono. An empty box as tall as the row, added
to every line, stretched the measure and closed the gap. WebKit then repainted
parts of that band separately, and what a repaint kept depended on what else the
page had put on a layer of its own.

One such layer held the author's name at the end of the line, added to stop an
earlier artifact, dark lines where the pointer had crossed a selection. With the
layer the strips appeared, and without it the dark lines did.

## Each row fills its own part of the selection

WebKit still decides what is selected, from a drag, a double click or the keys.
It no longer paints that selection in code: `::selection` is transparent there.

- `src/lib/diff/selected-code.ts` turns the page's selection into rows and
  columns. Copy reads its text from the same object, so what is painted is what
  is copied.
- `src/lib/diff/selection-band.svelte.ts` fills each row from that, as a
  background of the row's own code cell. Only the first and last rows ask the page
  where their selected text starts and ends.
- A changed word and a Find match have a background of their own, so they
  draw the selection over it, beneath their text.

The empty box and the author's layer are gone. Prose keeps WebKit's paint.

## The editors that show code in a browser do this

- [CodeMirror](https://github.com/codemirror/view/blob/main/src/draw-selection.ts)
  hides the native selection and draws a background behind the text, because
  native styling "will often leave gaps between lines and won't fill the
  horizontal space after a line".
- [VS Code](https://github.com/microsoft/vscode/blob/main/src/vs/editor/browser/viewParts/selections/selections.ts)
  gives every line a selection overlay of its own.

Trunk's first painter, removed on 2026-12-10, worked out positions from its own
count of columns, and drifted wherever the page disagreed. This one takes
positions from the page and heights from the row.

## A changed word is a little fainter when selected

The row's fill lies under the word's, so the word adds only
`--color-selection-word` at 40% on top. At full strength the two would put code
on a selected word below 4.5:1. A selected word now stands at least 1.4:1 from an
unselected one, the target the earlier record set. `just contrast` measures it.

## The real window is checked, since no page capture shows this

A snapshot of the web view leaves the selection out, and Playwright's newer
WebKit does not show the gap. The drive route's `capture` reads the window
itself. `just drive-native` drags a selection up and back at 110% zoom. On the
earlier paint that step failed in 8 runs of 8, and on this one in none of 8
(macOS 27.3, WebKit 22626.1.17). `just check` does not run it.

## Rejected

- Keeping WebKit's paint and moving the author's name off its layer: the dark
  lines come back.
- Waiting for WebKit 26d81a109e, which fills the whole line: Trunk runs on every
  WebKit from macOS 13.3, and that change says nothing about repainting beside
  other layers.
- A band drawn over the text: it tints the code it covers.
