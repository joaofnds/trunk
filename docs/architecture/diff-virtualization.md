# Diff virtualization

All three diff views, full-file, hunk and split, render through one virtual list over
one row model. `RenderedDiff` (rendered markdown) does not, and keeps its own element
record for navigation.

## The pieces

| File | Holds |
|---|---|
| `src/lib/diff/diff-rows.ts` | The row model: the kinds of row a diff flattens into, and the list of them the views draw. |
| `src/lib/diff/build-diff-rows.ts` | `buildInlineRows` and `buildSplitRows`, which make the rows from a diff. They share everything but how a hunk's lines become rows. Pure, no DOM. |
| `src/lib/diff/diff-row-heights.ts` | The height of each row: computed for code and chrome, or a key the list measures a comment row by. |
| `src/lib/diff/diff-row-lookup.ts`, `src/lib/diff/diff-steps.ts` | Which row draws a line or a thread, and which rows `]` and `[` stop at. |
| `src/lib/diff/diff-ranges.ts` | The edge drawn beside a thread's lines, from its first down to its comment. |
| `src/lib/diff/row-metrics.ts` | Character width and line height, measured from a probe element carrying the row's own font, and again when the page's fonts change. |
| `src/lib/diff/virtualized-diff.svelte.ts` | `VirtualizedDiff`, what every layout draws its rows with: their heights and widths in the pane, whether the pane is measured yet, and the `DiffNav` its host jumps through. |
| `src/lib/diff/measured-pane.svelte.ts` | The pane's width and the row font's size, and when each is measured again. |
| `src/lib/diff/diff-row-geometry.ts` | The width arithmetic of each layout: the columns a line holds before it wraps, the inline content width, and the split halves' pan ceilings. Pure, no DOM. |
| `src/lib/diff/diff-reading-place.svelte.ts` | Where the reader is, kept when another view or another wrap replaces the rows. |
| `src/lib/diff/diff-stepper.svelte.ts` | What `]` and `[` do: the step the reader is on, the next one, and the flash on it. |
| `src/lib/diff/diff-list-handle.ts` | What the mounted list lets the view around it ask for. |
| `src/lib/diff/diff-layout.svelte.ts` | `InlineDiff` and `SplitDiff`: the rows each layout makes of a diff, the line under a row, and what the blame column shows beside it. The hunk and full-file views share `InlineDiff`. |
| `src/components/diff/DiffSurface.svelte` | What the three views draw alike: the list, the comments and composer between its rows, and the clicks, hovers and keys on the code. Each view hands it a snippet for its code and header rows. |
| `src/components/diff/CodeLine.svelte` | One line: its marker, numbers and code, or one half of a split row. Its font, colors and column widths come from CSS and from properties `DiffSurface` sets once, since an inline style on every line slows each screen of rows scrolled in. |
| `src/components/diff/ExactVirtualList.svelte` | The list: the rows on screen and the room of the ones that are not, wired to the six modules below. |
| `src/lib/diff/diff-list-heights.svelte.ts` | Where each row starts, with live comment rows measured as they change. |
| `src/lib/diff/diff-list-viewport.svelte.ts` | Where the list is scrolled to, the code rows that window shows, and the sideways scroll published as `--pan-x`. |
| `src/lib/diff/diff-list-place.svelte.ts` | Keeps the part of a conversation being read, or the control with the focus, in place while rows change height. |
| `src/lib/diff/diff-list-jumps.svelte.ts` | Scrolls to a row once every height is known. |
| `src/lib/diff/active-range.svelte.ts` | Which conversation's lines the diff marks, from the pointer and the focus. |
| `src/lib/diff/held-rows.svelte.ts` | The rows a text selection starts and ends in, kept on the page. |
| `src/lib/diff/diff-nav.ts` | `DiffNav`, the handle a virtualized view publishes so the host can jump to a hunk or a line by row index. |

Code heights come from column counts and font metrics. A windowed code row cannot
supply a reliable measurement for the document. Comment rows have intrinsic height:
their text, editors and disclosure controls decide it. A second copy can stay collapsed,
wrap at the code's horizontal extent, or count the wrong amount of group padding.
The list measures the live row's border box, which includes the cards at the pinned
pane width and their spacing. Navigation waits for that geometry. Changes to a card
or the membership of a comment group keep the row at its anchor.

## Find in a source diff

Cmd+F opens Find above the active text diff. It searches the code rows in display
order, including rows outside the virtual window. Hunk mode searches the changes
and their displayed context. Full-file mode includes the surrounding file text.
In split view a context line counts once, and each side of a replacement has its
own occurrences.

Find treats the query as literal text and ignores case. Enter and Shift+Enter
step forward and backward, wrapping at either end. The list reveals the active
row, then the view brings the highlighted text into its clipped cell or wrapped
viewport. Escape returns to the diff.

## Scrolling and painted coverage

The native scroll offset and the main thread's rendered rows advance independently.
A finite row window positioned in the tall document can therefore leave the visible
area before the next render arrives. Complete DOM rectangles also do not prove that
WebKit presented those pixels: native captures on macOS 27.2.1 showed missing paint
with complete row coverage, including in a standalone WKWebView with all rows mounted.

The list separates the logical scroll extent from the painted surface:

- The outer viewport scrolls natively over the extent `T`: the exact total row height
  plus the trailing space the view passes, which keeps the selection's Comment action
  whole where it hangs below the last line. A list with no rows has no trailing space.
- A `position: sticky; top: 0` surface inside that extent has height `min(H, T)`,
  where `H` is the viewport height. It stays at the viewport while scrolling inside
  the file bounds. Its height is part of the extent, not added to it.
- One rendered offset `r = clamp(scrollTop, 0, max(0, T - H))` selects the mounted
  code rows. With only computed rows the list positions that window at
  `firstRowOffset - r`. With comments the document starts at `-r`. Runs of code
  reserve their computed height between the live comment rows, and each run mounts
  the code rows inside the window. The runs and comment rows stay in document order.
- `overflow: clip` limits painting to that surface without introducing another scroll
  container. The rows' horizontal sticky pins still belong to the outer viewport.

When a comment's size changes, the offsets, scroll extent and clip use the same new
height. A visible disclosure or editor keeps its place when the scroll bounds allow it.
The list yields to new scroll input. While reading
a tall thread, the list can anchor to a timeline entry or Markdown block and carry that
position to another diff layout. Offscreen comment rows outside the window are inert.
An inline editor takes focus when the reader opens it.

Between main-thread updates, native scrolling cannot move the finite row window out
of the in-range viewport. Content can lag behind input if the main thread is busy;
this design trades independent content motion for coherent painted coverage. It is
not a guarantee against arbitrary WebKit or GPU paint failures. At either end, the
native scroller and sticky containing block retain the bounce. Clamping `r` prevents
the rows from applying that overscroll a second time.

Moving rows with `top` instead of a transform did not remove the failure. Neither
did retaining previously mounted rows or rendering the entire file. Full-file DOM
also made a 90,000-line experiment take seconds to become ready. The stationary
surface adds one element while keeping the row window bounded.

The commit graph's list (`src/components/VirtualList.svelte`) paints its rows and
lane overlay inside the same kind of surface, after fast trackpad flings blanked the
graph the same way (TRUNK-523). Its viewport is padded and rows scroll through that
padding, so its surface sits at `top: -P_top` with height
`min(H + P_top + P_bottom, T)`, where `H` is the viewport's content box, and its
offset is `clamp(scrollTop - P_top, 0, T - surface)`. A surface limited to
the content box left a band empty at each edge. A change to the surface's rules
here applies to both lists.

## Why split view pans the way it does

Split view shows two halves that must stay side by side while a wide line is panned
across. The mechanism is a native horizontal scroller on the list viewport, plus one
shared offset:

- Each `PairedRow` is **one row**, `position: sticky; left: 0; width: 100cqi`, so the
  compositor holds it against the pan with no per-frame JavaScript.
- Inside sit two cells of `--split-half`, `50cqi` less half the blame column while it
  shows between them, with `overflow: clip`, so a cell never becomes a scroll
  container and cannot steal a wheel.
- Each cell holds a pinned line-number gutter and, beside it, a **clipped window**. The
  window carries `overflow: clip` and no transform; the content **inside** the window
  carries `translateX(calc(-1 * min(var(--pan-x), max(0px, var(--max-l) - var(--split-half)))))`,
  with `--max-r` on the right.
- `ExactVirtualList` publishes `--pan-x` from its scroll handler on the rows container.

Three traps, each of which shipped as a defect once and was caught only by rendering in a
real browser engine:

1. **Clip the window, not just the cell.** The gutter sits inside the cell's box, so a
   cell-only clip lets content translated left paint straight across the line numbers.
2. **Translate the content, not the window.** Transforming the clipping element moves its
   clip box with it, which slides the whole half out of the cell instead of panning
   within it.
3. **The panned content is `width: max-content` only when there is a pan.** Under word
   wrap it must be `width: 100%`, or a wrapped line runs past the window at a single
   line's height and the exact-height contract breaks.

A fourth is older and just as easy to re-derive: **never pin a column from a scroll
handler.** A scroll is composited before the handler runs, so a JavaScript-written pin is
one frame behind by construction and the pinned gutter visibly wobbles. The pin is CSS.

## Widths

Nothing reserves scrollbar width anywhere: `::-webkit-scrollbar` is `display: none`
app-wide and the themed thumb is a `position: fixed` overlay painted from `<body>`. So
`100cqi`, resolved against the container context on `DiffViewer.svelte`, is exactly the
width the reader sees, and a half is `50cqi` less half of what sits between the halves. Do not reintroduce a measured
scrollbar-width correction; it compensates a reservation that no longer exists.

Each side's pan ceiling is that side's **full** width, `(gutterChars + columns[n]) *
charWidthPx + SPLIT_CHROME_PX`, where the gutter is the line numbers plus the thread-marker column (`markerChars`), because both are pinned outside the
translated window. A ceiling built from text columns alone stops short of the widest line's tail.
The list's content width is the widest side plus what of the pane one half leaves over.

While the blame column shows, the inline gutter also counts its `INLINE_BLAME_CHARS`
columns of the row font. In the split layout it takes `SPLIT_BLAME_PX` from between
the halves, which narrows each half by half of it and leaves the gutters alone.

## What this cost, and what it bought

Opening an 89,999-line file in split view, full-content mode, measured in Chromium
against the real backend: the pre-virtualization render painted 179,998 row elements and
blocked the main thread for 5,258 ms at worst; the virtualized render mounts about 100
rows and blocks for 103 ms at worst.

A native WKWebView comparison on macOS 27.2.1 used the same 1,500-line fixture,
12,000px starting offset and eight-fling fast trace from
[`scripts/diff-scroll`](../../scripts/diff-scroll/README.md). The document-positioned
baseline had 7 missing-content frames among 415 captured frames; the stationary
surface had none among 409. Both mounted at most 118 rows. Animation-frame callback
gaps were 18ms versus 19ms at p95, and 32ms versus 29ms at maximum.

A separate paired 90,000-line opening measured 589ms versus 590ms to the ready DOM,
and 592ms versus 593ms to the next animation-frame callback. Both mounted 77 rows;
the candidate added one DOM element. These are single-run setup measurements,
not paint times or a statistical performance guarantee.

## Deliberate behaviour changes

- Line numbers are pinned in split view; they used to pan away with the code.
- The split hunk-header row takes a declared height, so its height no longer varies with
  which buttons the diff kind renders.
- One row per pair puts the two sides adjacent in DOM order, so a selection spanning
  several rows picks up both sides. It still carries no line numbers.

## Testing

jsdom reports zero for layout, so the component suites install a layout stub. Their
assertions can read rendered rows and inline dimensions, but do not resolve the CSS
that makes the surface sticky and clipped. Those properties need a browser check.

The component tests cover window bounds, variable heights, viewport-local offsets,
overscroll, short content and a shrinking model. The WebKit review regression in
`tests/visual/review-thread-geometry.test.ts` checks the last reply and composer against the viewport clip and hit testing after expansion.
It also exercises a conversation taller than the viewport, preserving the reading
position across layouts and returning to recent replies. The native capture checks
the pixels that the compositor presents. Geometry checks in the running app cover wrapping, comment folding,
selection, navigation, resizing and horizontal pinning.

Use the opt-in native experiment in `scripts/diff-scroll` for pixel regressions.
It records window-bound wheel input and ScreenCaptureKit frames, correlates DOM
samples through visible frame markers, and rejects incomplete or mistimed captures.
Its pixel oracle covers the synthetic added-file fixture and gaps of at least 64px;
comments, other layouts and physical trackpad distributions need separate checks.
Keep a failing baseline beside the candidate results. A green DOM test or one green
recording alone does not establish that the reported defect is gone.
