---
paths:
  - "src/**/*.svelte"
  - "src/**/*.css"
---

# UI rules

`docs/design-system.md` owns these rules and the guards behind them. This file
repeats its Principles, Tokens and Primitives sections for a session with a
Svelte or CSS file open, so a change there is a change here.

- Before drawing a control or a surface the app does not have yet, look at how
  Apple's Human Interface Guidelines, Linear, Raycast, Vercel's Geist, Radix and
  GitHub's Primer draw it, and start from what they agree on. The Git clients and
  editors that `AGENTS.md` names settle how a control behaves, and these settle
  how it is drawn. Write each departure with its reason into the primitive's row
  in the design system, or into the commit body where no primitive holds it.
- Judge a visual change from a screenshot of each state it draws, at rest,
  hovered, focused from the keyboard, pressed, disabled and busy, since markup and
  unit tests show the classes and never the result. Drive the served catalog or
  the app `just drive-build` builds through those states, because the capture `just
  visual` writes masks the text and shows each primitive at rest.
- Ring the keyboard focus with a 2px solid accent outline, 1px outside a control
  that stands alone, framed or not, and 2px inside one that runs to its
  container's edges. A list that keeps the focus while the arrow keys move its
  selection takes the `keyed-list` class instead. It fills the selected entry
  with `--color-selected-row-key` and strong text while the list holds the keys
  and leaves the grey `--color-selected-row` while they are elsewhere, so the
  fill shows which list the keys move. The commit graph and the file lists take
  `repo-rows` as well, which fills a selected row edge to edge with the accent at
  12%, and at 17% while the list holds the keys. João approved that tint for those
  two alone. A dialog draws no mark while it holds the focus itself.
- Draw hover in `--color-hover`, a selected entry in `--color-selected-row` and
  a pressed toggle in `--color-selected-segment` with strong text, never in the
  accent, because color on every state a pointer or a key can reach makes the
  screen loud. Spend the accent on what an element is or holds, never on where
  the pointer, the keys or the selection are, apart from a commit's or a file's
  selected row. That leaves the one primary action and any control that is accent
  at rest, which deepens its own fill on hover, the keyboard focus ring, a status,
  a link at rest, a chosen radio, a switch that is on, the text selection, and a
  mark such as a commit in the review.
  `src/markup-classes.test.ts` fails an accent utility under a hover, selected,
  pressed, current or highlighted variant, and an accent `var()` in a `:hover`
  or ARIA-state rule.
- Mark a selected, pressed or highlighted element across its whole box, with a
  fill or a full ring. Never mark such a state with a colored bar along one
  edge, at the left of a row or under a tab, because a one-sided bar is the
  stock mark of generated interfaces and reads as cheap. A rail that marks
  content, such as a diff's added and deleted lines, is not a state and keeps
  its edge. `src/markup-classes.test.ts` fails a one-sided inset shadow or
  border in a state color outside the rails it names.
- Grey a disabled control's text with the disabled text color and keep its
  frame plain, and give one that is filled at rest the muted fill, as `Button`
  does. Give a framed text field nobody can type in, disabled or
  read-only, the muted fill in place of the page color inside the same frame,
  as the framed variants of `TextField` and `TextArea` do, because a frame of
  the page color is what says a field takes typing. A read-only field keeps its
  text color, since its text is there to read and copy. A disabled `Tab` keeps
  its look and drops only the pointer cursor, so the strip holds still. Never
  fade a control with opacity, because a faded control keeps its hue and still
  reads as one to press. `src/markup-classes.test.ts` fails a `disabled:`
  opacity class. Hold a control whose work is under way with `busy`, never
  `disabled`, since `Button`'s `busy` keeps its full color and its focus while
  it turns the spinner.
- Draw no ring on a field the user types into, because the browser rings a text
  field on a click too and keeps the ring while the user types. Its caret, in
  the text color, marks the focus, and its frame steps up to
  `--color-border-control`, its own through `--shadow-field-focus` and a frame a
  caller draws around a `bare` field from a `:has(:focus)` rule on that frame. A
  read-only field has no caret, so it takes the accent ring, 1px in over its
  frame or 2px inside a `code` area. Leave a field's caret in the text color, as
  `src/markup-classes.test.ts` fails any other caret color.
- Draw icons from lucide, and lead a fold with a 12px chevron that points right
  while folded and down while open, because a typed symbol such as ▶ or ✓ draws
  in another weight and size. Size a glyph 12 inside text, a chip, a tag or a
  pill, 14 on a control or a row, and 16 standing alone, with lucide's own
  stroke. A fold's chevron stays 12 on a row. Name no size on a glyph
  inside a `Button`, a `RowAction`, a `GutterGrip`, a `Chip`, a `StatusPill` or a
  `Banner`, since each draws the glyph it holds at the size for its kind.
  `src/markup-classes.test.ts` fails a typed symbol, another numeric size and any
  `strokeWidth`.
- Give a status mark one shape and size in every resting tone, change only its
  hue, and name the state in words beside it. Only work under way changes shape
  and moves, as a spinning `LoaderCircle`, because a pulse pulls the eye to a
  state that asks nothing of the user, and a control whose change is under way
  keeps showing its state beside it.
- Raise a group one surface step above what it sits on, because a dark theme
  shows height as light, with rules inside its padding and a title stronger than
  its rows. Put a run of settings in `SettingsGroup`, which draws all three.
- Write markup with the theme's utilities. Where no utility says a static value,
  write a `<style>` rule that reads a token through `var()`, and where no token
  holds the value, declare it in `src/tokens.css` and map it in `src/theme.css`,
  because a literal in markup or in a rule is what the guards reject.
- Set a value computed at runtime with a `style:` directive. Hand one to another
  stylesheet as a `style:--name` directive, or as a rule in the component's own
  `<style>`, and register the name in `src/properties.css`.
- Draw every control, and every part of one, outside `src/lib/ui` with a
  primitive there. Add a variant to it and to its entry in
  `src/lib/ui/Catalog.svelte` when the look you need is missing, and add a
  primitive, as Adding a primitive in `docs/design-system.md` says, when none
  draws the control. A control drawn without one drifts from the app's frame,
  size and focus ring, and it is what the next session copies.
  `src/markup-classes.test.ts` fails the native elements that draw in the
  platform's own look, the `RAW_TAGS` in
  `src/__tests__/helpers/markup-guards/raw-controls.ts` and every `<input>` but
  `hidden`, and an
  element whose `role` makes it a button or a tab. No check sees a link styled
  as a button or a `<dialog>`. A choice among a few actions is a `Button` that
  opens the native menu, as each rebase row's is. A caller places, sizes and
  insets a primitive's element and leaves how it looks to the primitive, so a
  site that needs another look adds a variant.
