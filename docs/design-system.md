# Design system

Where a visual value comes from, what checks that it does, and how to add one.
The vocabulary is Tailwind's and the tooling is Biome's; nothing else is
installed for this. The migration onto these tokens kept every pixel but the type
merges that `docs/decisions/2026-10-03-design-system-migration-pixels.md` lists.

## Principles

`.claude/rules/ui.md` repeats these for a session with a Svelte or CSS file open,
so a change here is a change there.

- Before you draw a control or a surface the app does not have yet, look at how
  Apple's Human Interface Guidelines, Linear, Raycast, Vercel's Geist, Radix and
  GitHub's Primer draw it, and start from what they agree on. The Git clients and
  editors that `AGENTS.md` names settle how a control behaves, and these settle
  how it is drawn. Write each departure with its reason into the primitive's row
  under Primitives, or into the commit body where no primitive holds it, so the
  next reader can tell a choice from drift.
- Judge a visual change from a screenshot of each state it draws, at rest,
  hovered, focused from the keyboard, pressed, disabled and busy, since markup and
  unit tests show the classes and never the result. Serve the catalog as The
  catalog says and drive each sample through its states, and screenshot a screen
  the catalog does not hold through the drive route
  (`docs/build-environment.md`). The capture `just visual` writes masks the text
  and shows each primitive at rest, so it cannot stand in for those screenshots.
- Ring the keyboard focus with a 2px solid accent outline. Draw it 1px outside a
  control that stands alone, framed or not, as `Button` does, and 2px
  inside one that runs to its container's edges, as a list row and a tab do. A
  list that keeps the focus while the arrow keys move its selection takes the
  `keyed-list` class instead, as `SectionList` and the palette do. It fills the
  selected entry with `--color-selected-row-key` and strong text while the list
  holds the keys and leaves the grey `--color-selected-row` while they are
  elsewhere, so the fill shows which list the keys move. The commit graph and
  the file lists take `repo-rows` as well, which fills a selected row edge to
  edge with the accent at 12%, and at 17% while the list holds the keys. João
  approved that tint for those two alone, though it stands only 1.16:1 and
  1.27:1 against the pane. A dialog draws no mark
  while it holds the focus itself. A link takes the ring from the `a:focus-visible`
  rule in `src/app.css`, wherever it is drawn.
- Draw hover in `--color-hover`, a selected entry in `--color-selected-row` and
  a pressed toggle in `--color-selected-segment` with strong text, never in the
  accent, because color on every state a pointer or a key can reach makes the
  screen loud. Spend the accent on what an element is or holds, never on where
  the pointer, the keys or the selection are, apart from a commit's or a
  file's selected row. That leaves the one primary action
  and any control that is accent at rest, which deepens its own fill on hover,
  the keyboard focus ring, a status, a link at rest, a chosen radio, a switch
  that is on, the text selection, and a mark such as a commit in the review.
  `src/markup-classes.test.ts` fails an accent utility under a hover, selected,
  pressed, current or highlighted variant, and an accent `var()` in a `:hover`
  or ARIA-state rule.
- Open a choice among a few actions as the system's own menu, from a `Button`
  with `aria-haspopup="menu"` that names it or from a right-click, as the Pull
  menu and each rebase row's do. The system places it at a screen's edge, moves
  through it by key and says it to a screen reader, all of which a menu drawn in
  the page would have to repeat. A `Popover` holds what a menu cannot, such as a
  field or a panel.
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
  field on a click as well as from the keyboard and keeps the ring while the user
  types. Its caret, in the text color, marks the focus, and its frame steps up to
  `--color-border-control`, the edge a control draws. A field's own frame does it
  through `--shadow-field-focus`, and a frame a caller draws around a `bare` field
  does it from a `:has(:focus)` rule on that frame. A read-only field has no
  caret, so it takes the accent ring, 1px in over its frame or 2px inside a
  `code` area. The keyboard walk under The catalog fails a field the user types
  into that draws an accent ring or whose frame does not step up, and any other
  catalog control that draws the browser's ring or no focus mark, a
  `keyed-list` fill counting as one.
  `src/markup-classes.test.ts` fails a caret color other than the text color, set
  in a class, a style directive or a `<style>` rule, since a field takes its caret
  color from any element around it.
- Draw an icon from lucide. A fold leads with a 12px chevron that points right
  while folded and down while open, as the file tree and `Disclosure` draw it.
  `src/markup-classes.test.ts` fails a symbol a component types, a ▶, a ● or a ✓
  among them, because a typed symbol draws in the font's weight and size beside
  lucide's strokes. Size a glyph 12 inside text, a chip, a tag or a pill, 14 on a
  control or a row, and 16 standing alone, and keep lucide's stroke, so every
  glyph on a screen shares one weight. A fold's chevron stays 12 on a row. The
  same test fails another numeric size and any `strokeWidth`. Name no size on a
  glyph inside a `Button`, a `RowAction`, a `GutterGrip`, a `Chip`, a
  `StatusPill` or a `Banner`, since each draws the glyph it holds at the size for
  its kind.
- Set in the mono face only what a program reads, such as code, a SHA, an id or a
  branch's name in a chip, and the count in a `Badge`. Words stay in the interface
  face, with `tabular-nums` where their digits change, because a line that switches
  faces for "2mo ago" or "1 thread" makes the reader look for code in it. `Age`
  draws how long ago something was in that face, with the exact date for a pointer
  and a screen reader.
- Give a status mark one shape and size in every resting tone and change only its
  hue, with words beside it that name the state, as `StatusDot`'s dots do. Work
  under way is the one mark that changes shape and moves, the spinning
  `LoaderCircle` that `StatusDot` draws in the accent, because a pulse or a blink
  pulls the eye to a state that asks nothing of the user. A control whose change
  is under way keeps showing its state beside that mark.
- Raise a group one surface step above what it sits on, because a dark theme
  shows height as light and a darker well reads as a hole. Rule between its rows
  inside its padding, so a rule starts where the rows' text does and the group's
  outline stays whole, and title it stronger than its rows, as `SettingsGroup`
  draws it.

## Tokens

`src/tokens.css` is the one stylesheet that gives a color, a radius, a shadow or
a length in pixels its value. It declares them on `:root`, grouped by role,
and every other stylesheet, a component's `<style>` block included, reads them
through `var(--...)`, states a length as a `calc()` of `--u`, or states it in a
unit relative to the text, the viewport or the container (`em`, `ch`, `lh`,
`vh`, `vw`, `cqi`, a percentage). In a stylesheet, pixel counts are written in place
only where a token would name nothing: a border's or an outline's width, a
shadow's offsets, a gradient's stop positions, and a `1px` width or height,
which a rule drawn as a box and a visually hidden label take. The guards below
allow those. Two places hold a pixel count no guard reads: the `0px` a property
registered in `src/properties.css` starts from, and the `0px`s in the split
diff's pan transform.

| Group | Tokens | Rule |
|-------|--------|------|
| Unit and spacing | `--u`, `--space-N` | Every length token is a whole multiple of `--u` (4px). `src/tokens.css.test.ts` fails on one that is not, and on a length token nothing reads. |
| Chrome heights | `--bar-h`, `--row-h`, `--control-*-h`, `--banded-lg-h`, `--target-min` | `--bar-h`, `--row-h` and `--control-sm-h` are mirrored by the constants in `src/lib/chrome-heights.ts`, which the same test holds equal. A band that paints a rule adds that rule's pixel, `calc(N * var(--u) + 1px)`. |
| Radii | `--radius`, `--radius-pill` | A pill is round, not a multiple of anything. |
| Type | `--text-<step>` with `--text-<step>--line-height`: caption 10/13, small 11/14, callout 12/15, body 13/16, title 15/20, display 22/26. `--weight-regular`, `--weight-medium`, `--weight-semibold` (400, 500, 600). `--leading-none`, `--leading-tight`, `--leading-normal` (1, 1.25, 1.5). `--leading-prose`, `--leading-code` (20px, 16px). `--tracking-wide`, `--tracking-wider`, `--tracking-widest` (0.02, 0.04, 0.08em). | The sizes and line heights are the macOS text styles Caption 1, Subheadline, Callout, Body, Title 3 and Title 1. A single-line label sets a step and that step's line height together, never a px size; an em-sized prose block reads a unitless `--leading-*` so the leading follows the size. A wrapping paragraph at a fixed step, a comment's text, reads `--leading-prose`, and the lines of a code excerpt `--leading-code`: they are lengths, so a block of n lines stands a whole number of units tall where 1.5 of 13px or 11px would land between pixels and push everything under it off the grid. Three families name what the text is: `--font-sans` for the interface, `--font-prose` for what a person wrote to be read, a comment, a commit's message, rendered Markdown and the fields those are written in, and `--font-mono` for code. `--font-prose` holds the interface's family by default, so text set in the wrong one of the two shows no difference. The user can put a family of their own before each default and zoom the page while the app runs, and the system font spaces small letters wider apart, so code that measures text reads `pageText()` in the reaction that measures, as `measureTextWidth` and `measureRowMetrics` do, or it keeps the widths from before. Text inside an SVG keeps the spacing of an unzoomed page, so its `TextFont` says `insideSvg`. A commit's subject in a row or a header is part of the interface and stays in `--font-sans`. Code is `--font-mono` at the step its context uses rather than a step of its own. A command shown for the user to copy under the sentence it supports is the exception: it is the small step, one below the callout around it, as supporting text sits a step down from the line it supports. The same test pins the scale and fails on a `--text-*` outside it. |
| Colors | the oklch ramps (`--bg-*`, `--fg-*`, `--line`, `--accent`, the status hues) and the `--color-*` roles over them | A component reads a role, never a ramp step: the role is the name the theme mapping will declare, and the step is a raw value `src/tokens.css` reads alone. The lane colors are the exception, read by the graph as `--lane-N`, and by a tab group, which takes one of the eight as its color and names them, in order, Blue, Orange, Pink, Purple, Green, Cyan, Teal and Grey. Two of those names promise more than the hues keep: `--lane-7` is nearly grey rather than grey, and `--lane-0` and `--lane-5` sit 25° apart, so two groups in those colors are told apart by their names first. `--author-0` to `--author-7` are the discs that tell a file's authors apart in the blame column, given out by `src/lib/history/author-colors.ts` and read by an `Avatar` of the `author` tone through the `--author` its cell sets. A review thread's state, open, addressed, done, dismissed or stale, colors what shows it through `threadToneColor()` in `src/lib/review/review-filter.ts`, handed to the element's own rule as `--thread-tone`, so a new state is one token; `src/markup-classes.test.ts` fails a component that names a state's token itself. Every text/background pair is in `scripts/contrast/pairs/`, which `just contrast` measures inside `just check`. A mark that tells a control or its state apart goes in too, held to the 3:1 of WCAG 1.4.11: a switch's thumb against both of its tracks, a status dot, a disclosure's chevron. Where the accent is too light for a light mark to sit on, a fill reads `--color-accent-deep`. `--color-selected-row` is the grey a selected entry fills with, and a `keyed-list` that holds the focus points it at `--color-selected-row-key`, the strong text at 16%, one neutral step brighter, as `src/app.css` states once for every list. `--color-selected-lines`, the strong text at 5%, washes the run of diff lines a comment will be about, faint enough that a text selection over them keeps its band and every hue under the selection keeps 4.5:1. `--color-selection`, `--accent-lo` at 43%, is the selection's fill, and `--color-selection-inactive`, the strong text at 12%, its fill while the window is in the background; both are translucent so each token keeps its own color under them (`docs/decisions/2026-12-10-text-selection-paint.md`). `--color-selected-segment`, the strong text at 14%, is a pressed toggle, which a `TabStrip` lightens to 7% for its selected `Tab`. `--color-in-review`, the accent at 8%, washes a commit in the review session. |
| Fades | `--opacity-dimmed`, `--opacity-passed-by`, `--opacity-drag-ghost`, `--opacity-dragged`, `--opacity-pulse` | Text a user still reads fades only as far as its contrast allows: `--opacity-passed-by` keeps what a search or the pointer passes by at 4.5:1, and `--opacity-dimmed` a dropped rebase row. `scripts/contrast/pairs/` measures both. A stylesheet writes `0`, `1` or one of these. |
| Motion | `--duration-fast` (150ms) with `--ease-standard`, `--duration-tooltip` (80ms), `--animate-pulse`, `--animate-spin`, `--animate-appear`, `--animate-appear-late`, `--animate-leave-late`, `--animate-dim-late`, `--animate-grey-late`, `--animate-grey-framed-late`, `--animate-arrive` | What opens over the app with the pointer takes `animate-appear`, a fade, or `animate-arrive`, the same fade while it grows the last 3% to its size, and leaves at once. What a key opens for typing, a palette, the find bar or the rebase editor's form, takes neither, since the user is already typing. What stands in for content that is loading takes `animate-appear-late`, the same fade after half a second out of sight, because most reads end within a few frames and a line or a skeleton drawn for so short a time is a flash. What a late arrival covers takes `animate-leave-late`, which fades it out over the same moment and keeps it out of sight, as a busy button's label does under its spinner. What stays readable while its work is under way takes `animate-dim-late`, which eases its text to the muted color after the same wait, as a busy `Row` does. A control that waits for other work takes `animate-grey-late`, or `animate-grey-framed-late` where it has a frame, which eases it to a disabled control's grey after that wait, as a held `Button` does; a glyph in a color of its own inside one takes `animate-grey-late` too. `src/app.css` holds the keyframes and stills them all where reduced motion is preferred, though the late ones still wait. A stylesheet reads a duration from its token, and an animation a script runs reads `FAST_MS` through `motionDuration()` in `src/lib/motion-duration.ts`, which gives 0 where reduced motion is preferred. Every class that eases carries `motion-reduce:transition-none` in the same string, and a stylesheet that moves something says how it holds still under `prefers-reduced-motion`. `src/markup-classes.test.ts` fails either one missing, and `src/tokens.css.test.ts` holds `FAST_MS` to the token. |
| Layers | `--layer-pane`, `--layer-scrollbar`, `--layer-popover`, `--layer-toast`, `--layer-tooltip` | What stands over what across the window, lowest first (`z-pane` to `z-tooltip` in markup). `--layer-pane` floats over the pane it belongs to, as the find bar does. A modal dialog needs none, since the browser draws it over every layer. Parts of one pane order themselves with a number from -1 to 9, and a higher number fails, in a stylesheet through `tokens-layer.grit` and in a class through `src/markup-classes.test.ts`. |
| Shadows | `--shadow-1`, `--shadow-2`, the `--shadow-sm/md/lg` roles over them, `--shadow-hairline`, `--shadow-hairline-top`, `--shadow-field`, `--shadow-field-focus` and `--shadow-field-invalid` | Declared once here. A component reads one, or writes offsets with a token color. `--shadow-hairline` is the 1px rule a bar paints inside its own box (`shadow-hairline` in markup), so the band keeps the height its token declares, and `--shadow-hairline-top` the same rule over a part that starts under another, as each reply under a thread does. `--shadow-field` is a text field's frame, a 1px ring inside its box (`shadow-field` in markup) where a border would add 2px, so a field of one 20px line inside its padding is the 28px of a control. It draws in `--color-field-border`, so the frame of every field changes in that one role. `--shadow-field-focus` is the same frame while the field holds the focus, in `--color-border-control`, the edge a control draws, and `--shadow-field-invalid` the same frame in the danger color while what the field holds is refused. A selected `Tab` draws the same edge, which its `TabStrip` puts in `--shadow-segment`. |

### The theme

`src/theme.css` maps the tokens into Tailwind's namespaces with `@theme inline`,
one line per token, so markup reads the same vocabulary a `<style>` block does:
`bg-surface`, `text-text-muted`, `p-2`, `gap-1`, `h-row`, `h-control`,
`text-body`, `font-medium`, `font-mono`, `leading-none`, `tracking-widest`,
`shadow-lg`, `max-w-welcome`. The file holds no literal, only `var()` over a
token, and `src/theme.css.test.ts` fails on a color role, spacing step, chrome
height or text step that tokens.css declares and the theme does not map.

`inline` makes a utility carry the token's `var()` itself. Tailwind still writes
the theme variables it saw used onto `:root` inside `@layer theme`, and where a
theme key and a token share a name that line reads `--color-text:
var(--color-text)`, a cycle. It never wins: tokens.css declares its `:root`
outside every layer, and an unlayered declaration beats a layered one in the
cascade, which the same test pins by refusing an `@layer` in tokens.css.
Tailwind's `reference` modifier would stop the emission instead, but Biome's
parser takes one modifier after `@theme`, and `inline` is the one the utilities
need. A pill is `rounded-full`, which Tailwind generates without a theme value,
so `--radius-pill` has no mapping.

The block opens with `--*: initial`, which drops Tailwind's default theme. A
utility generates CSS only for a value the mapping names, so `text-sm`, `py-1.5`,
`bg-white` and the default palette emit nothing, and a class the markup spells
wrong fails `src/markup-classes.test.ts` rather than silently styling nothing.

Give the element that holds views covering each other, the tabs' repositories or
the graph under an open file, the `stacked` class of `src/app.css`. It lays its
children in one grid cell, so none of them needs an absolute place. Hide the
covered ones with `invisible` and `inertWhile`, which keeps their scroll position.

Give text whose end matters more than its start, a folder's path among them, the
`cut-front` class of `src/app.css`. Where the text does not fit, it keeps the end
in view and draws the ellipsis in place of the start.

A path loses whole folders before it loses a letter, as "…/review" for
"src/components/review". `dropFolders` (`src/lib/files/drop-folders.ts`) picks the
folders from the room the browser reports. `FilePathLabel` draws a file's path and
`FolderPath` a repository's folder, and both keep the ones they drop in the page, so a
screen reader and the row's name still have the whole path.
A name with too little room is cut in its middle, as "NoLinesW…s.svelte", since its
first words and its suffix tell it from its neighbors. `cutNames`
(`src/lib/files/cut-names.ts`) gives both names of a rename the same share of the room.
A branch's, a tag's or a remote branch's name takes `RefName`
(`src/components/RefName.svelte`), which cuts it the same way in a row or a chip, since
the end of a long one is often all that tells it from the one above.

### Runtime-set properties

A component that computes a length for a stylesheet to read, a diff view's row
heights, the split view's pan offset, the inset a markdown container pads its
prose with, hands it over as a custom property: a `style:--name` directive, or a
rule in its own `<style>`. `src/properties.css` registers each one with
`@property`, its syntax, whether it inherits and the value it holds where nothing
set it, so the read side never falls through to an unset value. A length is
registered with syntax `"*"` rather than `"<length>"`, because WebKit applies the
page zoom to a registered length twice, once where the property is computed and
again where the `var()` is used, and every length handed over that way would grow
with the square of the zoom. A token has a value and belongs in `tokens.css`; a
property here has none until a component supplies one. `src/properties.css.test.ts` fails a registration
nothing sets or nothing reads, one missing a descriptor, which a browser drops
without a word, a length typed as `<length>`, and a `style:--` directive with no
registration behind it.

### Adding a token

1. Declare it in `src/tokens.css` under its group. A length is `calc(N * var(--u))`; a color is `oklch(...)` or a `color-mix(in oklch, ...)` of tokens.
2. Give it a reader in the same commit. An unread length token fails the test above.
3. A text or background color gets its pair in `scripts/contrast/pairs/`, with the WCAG target it must clear. Text aims for 7:1. 4.5:1 is enough in a passing state, such as a selected row or a row a search dims, where 7:1 would wash the color out. A mark that is not text needs 3:1, and WCAG asks nothing of a disabled control.

## Primitives

`src/lib/ui/` holds the components a screen is built from. Each is plain Svelte
over the theme's utilities, with a typed variant map and no `class` or `style`
prop: a caller that needs a different look adds a variant, which the catalog
then shows, rather than overriding one call site.

| Primitive | Props | Use |
|-----------|-------|-----|
| `Button` | `variant`: `primary` (the one action a surface commits, solid accent), `secondary` (the default: outlined, neutral), `ghost` (borderless, for chrome like a close or chevron), `accent`, `danger`, `success`, `warning` (soft tinted, for an action whose tone carries meaning: stage, discard, confirm a rebase), and `incoming`, the same soft tint in the merge editor's incoming color, for an action that takes the incoming side, as `accent` does the current side. `size`: `xs`, `sm`, `base`, `md` (default), `lg`, one control height each. `xs` sets its text in the small step, whose 14px line fills the 16px frame inside its border, for a button that sits in a line of small text. `sm` is the button inside a 28px bar, which leaves it 4px above and below, as a review card's Dismiss and Mark Done are. `base` is the 24px button that stands on its own in a dense panel, set in the callout step with 12px sides, as the review panel's header actions are. `icon` squares it to its height and drops the side padding; give it an `aria-label`. An `icon` button at `xs` is the 16px square a tab's close takes. `wrap` lets the label of a standalone text button wrap within the width of its container. The size sets its minimum height. A flex row can wrap its items onto another row to give each button that width. `tooltip` is what it says under the pointer (Tooltips, below). `busy` holds it while its action is under way: it keeps its look, its focus and its width, takes the progress cursor, says `aria-busy` and `aria-disabled`, and ignores a press, so a toolbar action that is running reads as running rather than as unavailable. Once the work has taken half a second, its label or glyph fades out and the app's `LoaderCircle` fades in over the same place, as Radix draws a loading button, and work that ends sooner draws no spinner, which Primer asks for because a spinner shown for a moment is a flash. Every variant steps its fill under the pointer and steps it again while it is held down, as Radix's and Primer's buttons do: a tinted one through its tone's `-hover` and `-pressed` fills, `primary` to the brighter accent and then to the deeper one, and `secondary` and `ghost` through `--color-hover` and `--color-selected-segment`. The step under the pointer fades over the fast motion duration, or changes at once where reduced motion is preferred, and the press always shows at once, so a quick click is seen. A busy or disabled button takes neither step. `held` is for a button that has to wait for other work to end, as Push does while a pull runs: it refuses a press at once, with the progress cursor and `aria-disabled`, and keeps its look and its focus. Once that work has taken half a second it greys the way a disabled one does, so work that ends sooner never flashes the buttons around it. `disabled` and `busy` win over it, so a caller hands it the plain "something is running" and marks the button that started it `busy`. A surface that keeps its `primary` action pressable to say what is missing draws it `secondary` until it can run, as the commit form does before a file is staged and a summary written, so the accent never fills a button that would refuse. Everything else (`onclick`, `aria-pressed`, `type`) passes through to the element, `type` defaults to `button`, and `tabindex` to `0` (The Tab order, below). `joined` is for a button inside a `ButtonGroup`: it gives up its own frame and height to the group and rounds only the corners at the group's ends. `compactHeader` is for a `ghost` button in the compact bar over a file or a hunk in the diff: its hover fill steps up to `--color-selected-row-key`, since its group is already washed about as bright as a plain hover, and its focus ring touches its edge, so the ring fits inside the bar's height. | Every button. A pressed toggle sets `aria-pressed`, which the primitive paints in `--color-selected-segment`'s neutral fill with strong text inside a frame in the strong border color, or in the fill and text alone for a `joined` button, whose border is its group's seam, so a toggle that is on reads as raised in the same step a selected tab takes and never in the accent. `disabled` greys every variant the way a disabled `TextField` and `Switch` grey, with the muted fill, the plain frame and the disabled text, and a `ghost` in its text alone, never at a lower opacity, since a faded accent reads as a second, darker blue button; a pressed toggle that is disabled greys the same way. It says so with `aria-disabled` and never with the element's own attribute, which takes the focus and the pointer away, so a pager keeps the focus when its own press reaches the end, and the button still says what it is under the pointer. GitHub Desktop and VS Code draw theirs the same way. Where a user could not tell why it is off, give `disabledReason` in place of `disabled`, which becomes its tooltip and its description. |
| `ButtonGroup` | It draws one border-colored frame, whether a button inside it is pressed or not, since a pressed button shows its own state. `size`: `xs`, `sm`, `base`, `md` (default), `lg`, the size its buttons are set in, whose height it takes, so a group stands as tall as a lone button of that size beside it. Its children are `<Button joined>`, or a control styled to the same height. | A split button (an action and the chevron that opens its other strategies), or a few peer choices for one thing, as the merge editor's Output offers Take Current, Take Both and Take Incoming for a conflict, drawn as one control. It is a `fieldset`, which is a group to assistive tech without a `role`, and it draws the frame as an inset ring and the seams as dividers, so the buttons keep the height their token declares. |
| `CancelConfirm` | It asks for a decision: a plain Cancel first, then `confirm`, the main action, last, so the main action stands where a reader ends. `cancel` and `confirm` take what a `Button` takes, `confirm` its `label` too, and its `tone`: `primary` (the default, solid accent), `danger` for an action that destroys, or `success` for starting a rebase. Its children are another way out, drawn between the two. `size`: `md` (the default) in a modal dialog, `sm` in an anchored dialog, a banner, a bar or a card. | The buttons of every dialog, the push recovery banner, the bars that confirm a delete, the rebase editor's footer and the restart an update asks for. `src/markup-classes.test.ts` fails a `Button` that reads Cancel beside another one outside it. The comment editor's row is the exception it lists, since its Cancel stands among a toolbar's ghosts and can be at work itself. |
| `LinkButton` | `tone`: `inherit` (the default: the color of the text around it), `muted`, `accent` or `danger`. The first two brighten to the strong text color under the pointer and the focus ring; `accent` and `danger` keep their color and gain only the underline. `mono` sets it in the mono face, for a SHA, a path or an id. `truncate` fills its parent's width and ends an overflowing label with an ellipsis. It takes its size and weight from the text around it, so the caller sets those on the parent. `disabled` greys its text in every tone and drops the underline, and keeps the focus and the tooltip as a `Button`'s does. `tooltip` is what it says under the pointer (Tooltips, below). Everything else, `onclick` included, passes through to the element, `type` defaults to `button`, and `tabindex` to `0` (The Tab order, below). | A trigger that reads as text: a commit summary that jumps to the commit, a SHA that copies itself, a review title that activates it, a file ref that opens the code. It draws no frame and underlines under the pointer and the focus ring. |
| `ShowMore` | `open` is whether what it cuts is whole, bindable. It is an accent `LinkButton` in the small step that carries `aria-expanded` and swaps its wording: `more` is what it says while cut, "Show more" by default, and `less` what it says while whole, "Show less" by default, both the caller's to set where it can say how much there is. Cutting again brings it back into view, since the text above the reader goes. The caller does the cutting. | The rest of a long commit message, and the lines of a comment's excerpt past the first ten. `src/markup-classes.test.ts` fails "Show more", "Show less" or "Show fewer" worded outside it. |
| `Banner` | `tone`: `warning` for what the user has to deal with, `info` for what is under way, or `neutral`, in the muted tint, for what a pane leaves out, because the user asked it to or because the view cannot show it. It is a strip across a pane, tinted in its tone and ruled under, at least 32px tall and as tall as what it says. `icon` is a glyph before it in the tone's own color, which it sizes. Its children are a row, words first and the buttons after them, the words in the callout step. Everything else, `role` included, passes through to the element. | The merge, rebase, cherry-pick, revert, bisect or `git am` under way above the working tree, what to do about a push that failed, and the whitespace changes a diff leaves out. `src/markup-classes.test.ts` fails a banner color painted outside it. |
| `PaneBar` | Its children are what the pane or the section holds, a title in the callout step at the semibold weight or a sentence about it, and `actions` a snippet of buttons at the trailing edge. `lead` is what stands first: `words` (the default) start 12px in, over the text of what is under the bar, and a `mark`, such as a `Badge`, a `Button` or a field, starts at 8px, since its frame holds its own words about 4px further in. The actions always end 8px from the edge, so a button keeps its place as one view takes over the pane from another. `raised` lifts it to the raised surface, for the bar over sections that have bars of their own. `wraps` lets the actions drop to a line of their own where the pane is narrow. It is the chrome-bar height with a hairline under it. Everything else passes through to the element. | The head of a pane or of a section that does not fold: a commit's detail with its Notes and its files, a comparison, the working tree, a file's history, the rebase editor, the list of reviews, and each side and the output of the merge editor. A section that folds takes a `Row` as its `header` or `band`. The page of a review sets its own bars at the page's 16px. `src/markup-classes.test.ts` fails a bar that sets its insets itself. |
| `Radio` | `checked` says whether it is the one of its set that is chosen: a small ring, holding the accent dot while checked, whose ring brightens to the text color under the pointer while it is not checked. It is a toggle button that reports `aria-pressed`, not a radio input, since choosing its own is all it does; give it an `aria-label` naming the choice. `tooltip` is what it says under the pointer (Tooltips, below). `variant`: `button` (the default) is that control, and `mark` the same ring with no control behind it, hidden from assistive tech. Everything else passes through to the element, `type` defaults to `button`, and `tabindex` to `0` (The Tab order, below). | The marker of the active review in the review list, which makes its own review active when pressed, and the mark in the legend under that list. |
| `Swatches` | `choices` are the colors of one set, each a `value`, a `name` for assistive tech and any CSS `color`; `value` is the chosen one, and `onselect` asks for another. `label` names the set. It is a `radiogroup` of round swatches, and the chosen one stands inside a ring of the strong text color off a gap of the raised surface, since an accent dot would be lost on some of the colors. It is one Tab stop, the chosen color, and the arrow keys go round the set, choosing as they go. | The colors of a tab group in its editor. |
| `TextField` | One line of typed text, an `<input>` whose `type` defaults to `text`, with `value` bindable. It requires an `aria-label`, or the `id` its caller's `<label>` points at, since a placeholder goes once the user types. `onkeydown` hears no key an input method takes, so the Enter that confirms a composed word submits nothing. `variant`: `field` (the default) frames it inside its box with `shadow-field` on the page color, sets it in the callout step, and, while it has the focus, steps its frame up to `shadow-field-focus` and leaves the caret to mark it where Radix Themes rings a text field, since a ring drawn on a click and kept while the user types repeats what the caret shows, with the accent ring 1px in over the frame only while read-only. `aria-invalid` keeps that frame in the danger color through `shadow-field-invalid`, focused or not, beside the words that say what is wrong, as Primer frames a field that failed its validation; `title` is the same field with its text in the title step, semibold and strong, for a name edited in place of the heading that shows it; `bare` draws no frame, fill or ring and takes its type and color from the element around it, for a field inside a frame its caller draws, as the find bar's is, where the caret shows the focus. `size`: `sm`, `md` (the default) or `lg`, one control height each, for `field` and `title`. `leading` is a snippet for a glyph before the text, in the subtle text color, and `trailing` one for a mark after it, such as a character count. With either, the input keeps its frame, height and focus and keeps its text clear of them, and the glyph and the mark lie over its ends and let a press through, so a press anywhere on the field lands in the text. `prose`, on `field` alone, sets the text in the text font, for a line of a message rather than a name or a filter. `disabled` greys the text, and `disabled` or `readonly` fills a `field` or a `title` with the muted fill inside the same frame, with no opacity, so it never reads as a field to type in. A read-only field keeps its text color. `bare` stays transparent, because its caller draws its frame. Everything else (`id`, `placeholder`, `aria-*`, `autofocus`, events, an `{@attach}`) passes through to the input, and a caller that needs the element binds it with `bind:ref`, which clears once the input is gone, as `bind:this` does. | Every line of typed text: a dialog's fields, the commit summary and its count, the branch filter and its glyph, a list's filter, a review's title edited in place, the find bar. |
| `FieldError` | Its children are the sentence that says why the field above it was refused, in the small step and the danger color, 4px under the field and flush with its frame, as its label is. A pane form with no label pads it by 4px, so it starts where the bare words of the pane do. It is an `alert`, so it is read out as it arrives. `id` is required, and the field carries it as its `aria-describedby` beside its `aria-invalid`. It takes no part in sizing what holds it, so a dialog as wide as its content keeps its width when the sentence arrives. The caller takes it away once the field is edited, and moves the focus to the field when it shows one. | Why a commit was refused, and why a branch or a tag cannot take the name typed for it. |
| `PaletteField` | The search field at the top of a `Dialog` palette. It runs edge to edge on the raised surface, ruled under, in the body step, and draws no ring, since it holds the focus for as long as the palette is open. `leading` and `trailing` are snippets for an `icon` `Button` at either end, such as the one that goes back or the one that shows hidden folders, inside the same rule. `search` is the `ListSearch` (`src/lib/list-search.svelte.ts`) it types into, which holds the text and the entry Enter takes. New text marks the first entry, its best match, and shows the list from the top, so Enter never takes an entry marked for an earlier search. `list` is the list under it: its `id`, whether it is `open`, and the id of its `active` option, which the field names to assistive tech, since the focus never leaves the field. `onkeydown` hears no key an input method takes, as a `TextField`'s does. `aria-label` is required. `placeholder` and `aria-describedby` pass through to the input, and `bind:ref` binds it. | A palette's search: recent repositories, tracked files and fonts. |
| `TextArea` | Several lines of typed text, a `<textarea>` with `value` bindable, named as `TextField` is, whose `onkeydown` hears no key an input method takes, as `TextField`'s does not. `variant`: `field` (the default) takes `TextField`'s frame, fill, size, focus and invalid frame, sets its text in the text font on the prose leading a unit inside its frame above and below, so one row of it stands as tall as a one-line field and n rows a whole number of units, and lets the user drag it taller; `bare` draws no frame, fill, ring or resize handle and takes its type and its color from the element around it, for a field inside a box its caller draws, and `inset` is the room it keeps around its text there: `field` (the default) a field's, `card` a card's; `code` runs over its caller's surface with no frame and no resize handle, leaves the focus to its caret, rings it 2px inside its edges while read-only, and takes its face, size and leading from the code pane it fills, which sets them once for every layer it stacks. `painted`, on `code` alone, hides the area's own text and keeps its caret and its selection, for a pane that paints the text under it at `CODE_INSET`, the inset the area keeps, as the merge output paints its highlighted lines. `placeholder`, on `field` and `bare`, is the hint an empty area shows. The area draws it as a layer of its own cell, at the text's inset and type, and never hands it to the browser, because WebKit lays a textarea's own placeholder out at the page zoom twice, and above 100% the hint would then scroll the empty area sideways. `grows`, on `bare` alone, makes the area as tall as its text, inside the least and the most height its caller gives the grid around it, and it scrolls once the text is taller than that. `fill` takes the height of the box its caller sizes and drops the resize handle. `rows` sets its height in lines. `disabled` greys the text, and `disabled` or `readonly` fills a `field` with the muted fill inside its frame, as `TextField`'s does. A `code` area keeps its caller's surface while read-only, since it is a code pane rather than a field. `tooltip` is what it says under the pointer (Tooltips, below). Everything else passes through to the textarea, and `ref` binds it, as `TextField`'s do. | A commit's description, a multi-line field in a dialog, a rebase message's body, the comment editor, the merge output and a merge's base and recovered draft. |
| `RowAction` | `tone`: `subtle` (the default, for an action a row reveals under the pointer), `muted`, `text`, `success` (stage), `warning` (unstage), `danger`, or `destructive`, a delete that rests subtle and turns danger under the pointer and the focus ring, for one that sits on every card or row of a list. `subtle`, `muted` and `text` brighten under the pointer. `size`: `target` (the default) fills the minimum hit target, `compact` hugs its glyph inside a row's text line. It draws no frame and no fill, so the glyph is the whole control; give it an `aria-label`. `busy` holds it while its work is under way: it keeps its look, its focus and its place, takes the progress cursor, says `aria-busy` and `aria-disabled`, and ignores a press, so the press never reaches the row under it. `held` is for an action that has to wait for other work to end: it refuses a press at once and greys its glyph only once that work has taken half a second, as a `Button`'s does. `tooltip` is what it says under the pointer (Tooltips, below). Everything else, `onclick` included, passes through to the element, `type` defaults to `button`, and `tabindex` to `0` (The Tab order, below). | An icon-only action on a row or a section header: the eye that hides a ref, the plus that creates a branch or stages a file. `disabled` greys the glyph and keeps the focus and the tooltip as a `Button`'s does. The caller decides when it shows, with the `hidden` attribute or a wrapper the row reveals. |
| `Row` | `variant`: `inset` (the default) is a rounded row held off the list's edges and `flush` one that runs to them and keeps the arrow cursor, both taking the hover color under the pointer; `header` is the bar over a section, edge to edge at the chrome-bar height, which takes none and sets no type, so its label does; `band` is the header of a panel's section, with a hairline under it; both keep their actions whole and give their label the width the actions leave, so the caller truncates it; `entry` is a rounded row of a list that stands alone, as tall as its label inside its padding, which takes the hover color; `title` is the surface bar with a hairline and a medium label that names the rows under it in a scrolling list, and `divider` the surface bar ruled above and below that parts two runs of them, both as tall as the frame the list's layout reserves. `first` leaves a `divider`'s upper line out where it starts its list right under a bar, whose own line parts the two; `item` is a row of a list or a tree at the row height, edge to edge, and `parent` the row that folds the items under it, both taking the hover color; `fill` takes the whole box of a frame its caller sizes and paints and pads nothing, so its children do, for a row whose height and background are computed at runtime. `tone`: `plain` (the default) and `muted`, which dims its text; `current` marks the one row that is checked out with a frame in the strong border color and stronger text, which the pointer does not change. `busy` is for a row whose work is under way: it says `aria-busy`, and its text eases to the muted color once the work has taken half a second, so work that ends sooner changes nothing before its result shows. The caller sets `busy` on the action that started it too. On a section header, `wrapActions` gives the label and count their natural width and moves the actions to the next line when needed. Before that, a section header drops the words its list already shows, such as the count of its rows, in a container query, so it keeps to one line in half a laptop's screen. `actions` is a snippet of `RowAction`s or `Button`s drawn at its trailing edge, beside the primary button and never inside it; put them at the snippet's top level, since a click between two actions lands on the row only when no wrapper holds them. `reveal`: `hover` (the default) shows them under the pointer or while focus is in the row and gives the label their width otherwise, `fade` shows them on the same terms while holding their width at rest, `pointer` shows them under the pointer alone, for a row that keeps the focus after a click, and `always` keeps them. `keepsActionRoom` holds the width of actions that `hover` or `pointer` hides, for a row that ends in a mark with a tooltip of its own, so the mark is still there once the pointer gets to it. `detail` is a snippet for a second line under an `entry`'s label, inside the primary button, which runs the row's whole width beneath the actions while they stay on the label's line, as the meta line under a review's title in the review rail does. The actions then stand level with the label's first line, and a glyph in the last one ends where the detail does. `actionsLine`: `label` (the default) keeps the actions beside the label, and `detail` moves them beside the detail so the label has the row's whole width, for a list whose labels are what the user reads, as a file's history is. `role`: `option` or `treeitem`, for a row whose list holds the focus and the keys; hand the focus back to the list from `onfocus`, with `preventScroll`, unless the row answers Enter and Space itself, as a directory does. `selected` paints the row the list's cursor is on in the grey selected-row fill and sets `aria-selected`; inside a `keyed-list` that holds the focus the fill is the neutral `--color-selected-row-key`, one step brighter, and the row's text draws strong. `hover={false}` leaves the hover color to the element around the row, for a row that shares one surface with a control beside it, as a review's radio in the review list does, so the two do not paint it twice. `indent` is a length that steps the label in for a row nested in a tree. Its children are the label, laid on one line. The primary button rings its focus inside the row's edges, as a list row runs to them. `tooltip` is what it says under the pointer (Tooltips, below). Everything else (`onclick`, `ondblclick`, `oncontextmenu`, `aria-label`) passes through to the primary button, `type` defaults to `button`, and `tabindex` to `0`, or to `-1` for a row with a `role` (The Tab order, below). | One row of a list whose whole width is a control: a branch or a stash in the sidebar, a recent repository on the welcome screen, a file or a directory in a file list, a conflict's header or one of its lines in the merge editor, the header that folds a file in the diff, or the header that folds its section in the sidebar or the staging panel. A right-click on an action reaches only that action, so the caller hands it the row's menu where it should open there too. Shift+F10 and the menu key raise the same right-click on the focused row, or on the selected one of a list that holds the focus, so a menu answers the keyboard with no handler of its own (`src/lib/focused-menu.ts`). |
| `ListOption` | `role`: `option` (the default, in a `role="listbox"`) or `menuitem` (in a `role="menu"`). `layout`: `row` (the default) lays its children on one line, `stack` puts each on its own. An option takes `selected`, which sets `aria-selected`, and `highlight`: `selection` (the default) paints the selected one in the selected-row color, `hover` paints it in the hover color. A menu item takes neither, since a menu has no cursor, and fills with the hover color and strong text under the pointer. It fills the list's width, aligns left and takes its type from the list around it, so the caller sets the size on the listbox or menu. Everything else passes through to the element, `type` defaults to `button`, and `tabindex` to `-1` as an option and `0` as a menu item (The Tab order, below). | One row of a popup list: a file in the finder, a repository in the picker. |
| `ListMessage` | The one line a list says about itself, in the muted callout step at the inset of a list's text. It is the `status` live region, so it is read out as it changes. With no children it says nothing and keeps that region mounted, empty and out of the layout, so a caller keeps it mounted and hands it children once there is something to say. `id` is for the field that describes itself by it. A message in place of a whole pane is a `PaneMessage`. | A filter or a search that leaves no row: the file finder, the font picker, the sidebar's refs, the recent repositories, which also say there which one is opening or why a folder cannot be listed. |
| `Chip` | `tone`: `accent` (the default) tints it with the accent, `neutral` with the muted tint and the border color, for a chip that sits beside the accent one, `warning` with the warning tint, for a name's place that holds none, and `lane` in the color an ancestor hands it through `--lane`, for a ref named where its color is drawn: the graph lane it heads, or the side of a merge it came from. `lane-hollow` is the `lane` chip with its ring and no fill, for a thing of that color set aside. Each tone deepens its own tint under the pointer, and `lane-hollow` takes a fainter tint than `lane` rests in, so it still reads as hollow. The tint fades in over the fast motion duration as a `Button`'s does. It is a pill of the small control height, set in the mono face, or under `warning` in the sans face, since it holds words, and under `lane` in the sans face of the graph's ref pill it stands for, semibold where the pill is medium, and its children are a glyph and the ref's name or the commit's short SHA. `truncate` lets it shrink to an even share of its row, never past its whole width, and ends its name in an ellipsis while its glyph keeps its size, so the caller sets the name in an element of its own beside the glyph. A ref's name there is a `RefName` in the tone's font from `CHIP_FONTS`, which keeps both of its ends. `tooltip` is what it says under the pointer (Tooltips, below). Everything else passes through to the element, `type` defaults to `button`, and `tabindex` to `0` (The Tab order, below). A glyph leading the name takes some of the padding before it, and a button chip with no glyph is padded evenly. `variant`: `button` (the default) is that control, and `label` the same pill with no control behind it, no pointer cursor and no hover tint, which takes only `tone`, `truncate` and its child, the name alone, padded evenly since no glyph leads it. | A pill that names a ref or a commit and acts on it: a parent or a child in the detail panel's lineage row, which jumps to it, or copies its SHA over a rebase plan, which has no history to jump in, where the first parent is accent and a merge's other parents are neutral; a branch named in the rebase editor's header, the merge or rebase banner, the staging panel's header or its rebase bar, drawn by `BranchChip`, which copies the name, and in the lane tone the branch heading a section of the review panel, marked with the graph's laptop glyph for a local branch; a commit no branch points at, as the base in that header or the commit the staging panel's rebase bar replays onto, drawn by `CommitChip`, which copies its full SHA; and in the warning tone the words “no branch” where the staging panel's header would name one, which opens the dialog that creates it. As a label, a name with nothing behind it to copy: the root in that header, the `???` the banner shows for a side git names no branch for, and in the lane tone the revision each side of the merge editor came from, in that side's color. In the lane tone, the head of a tab group in the tab strip, which folds and unfolds the group and reports it through `aria-expanded`, moves the group with its tabs one place along the strip on Cmd or Ctrl with Shift and a left or right arrow, as a focused tab moves, and opens the group's editor on a right-click, whose Move Left and Move Right do the same by clicks. Folding deepens the tint while keeping the outline, name and width. The tooltip and accessible name include the tab count. An unnamed group reads “Unnamed group”. In the `lane-hollow` tone, a closed tab group, which stays where the group stood: its name and the count of its tabs, a click reopening the group and a right-click opening its menu with Reopen Group and Forget Group. Chrome hides a closed group in its bookmarks bar instead, which leaves the strip no trace of where the group was; João chose to keep the chip in place. Apple's HIG, Linear, Raycast, Geist, Radix and Primer draw no tab groups, so the chip follows the browser that does, Chrome, whose group header is a tinted pill with the name: It leads with no fold chevron, a departure from the rule that a fold leads with one: João chose Chrome's look. The tooltip names the action. |
| `Keycaps` | `keys` are the keys of one shortcut in the order they are pressed, each as a Mac keyboard prints it. It draws one cap to a key, a box of the smallest control height with the small radius, its key set small in the sans face on the raised surface, and names `⇧` Shift on Windows and Linux, whose keyboards print the word. `shortcutKeys` in `src/lib/keyboard.ts` puts Cmd or Ctrl before the keys that need it. | The submit hint under a comment composer, and each entry of a `KeyLegend`. |
| `KeyLegend` | `shortcuts` are the keys the view answers to, each a `keys` for its `Keycaps` and the `action` they take, named in title case as the button or menu entry that does the same is. It is a list named Keyboard shortcuts, in the small step and the muted color, that breaks between two shortcuts where the view is narrow and never inside one. It draws no bar, so the caller gives it the footer it stands in. | The foot of the review page, the merge editor, the rebase editor, and the picker while it shows a machine's folders. |
| `Badge` | `tone`: `plain` (the default, the text color at the medium weight) for an id or a SHA, `muted` (the muted color at the regular weight) for a count. It is a box of the smallest control height with the small radius, filled with the chip color and set in the caption step of the mono face, with no border, so it reads as a name rather than a span or a ref. As a button it brightens its text to the strong text color under the pointer. `tooltip` is what it says under the pointer (Tooltips, below). `variant`: `button` (the default) is that control, and `label` the same box with no control behind it, which takes only `tone`, a `tooltip` and its child. Everything else passes through to the element, `type` defaults to `button`, and `tabindex` to `0` (The Tab order, below). | A short id or count set apart from the text around it: a review's id in the panel's header, a commit's SHA on its bar in the review panel, in the commit detail's toolbar and on each side of a comparison, which copies the full SHA, the commit a state change names, and the commit a follow left and the copy it moved to; as a muted label, the number of reviews in the review list and in its archived section, and the number of files beside each section's title in the staging panel. |
| `StatusPill` | `tone`: `neutral` (the default) outlines it in the border color with the muted text, for a state still open; `done` tints it in the success color, for one settled; `lane` in the color an ancestor hands it through `--lane`, for one part done on that side. It is a pill of the small control height, set in the small step of the sans face, whose `done` and `lane` tones are framed and filled at the soft variants' 30% and 9%, while `neutral` has the frame alone. Its children are a glyph and the state. It is a label, never a control. The review panel's `StatePill` draws a thread's state in the same shape and stays its own component, since it maps review states to their labels. | How far one side of a conflict is taken, in its header in the merge editor: Taken, so many of so many lines, Unresolved while neither side has anything taken, or Not taken while this side has nothing taken and the other side has some. The conflict the merge editor's Output offers its choices for, named Conflict and its number. |
| `GutterGrip` | It draws no frame, no fill and no type of its own, so its children, the line-number cells, are the whole control, and it keeps the pointer cursor and stays out of the text selection. It carries `data-gutter-grip`, which the row around it reads to tint itself under the pointer. `tooltip` is what it says under the pointer (Tooltips, below). Everything else (`onmousedown`, `onclick`, `onkeydown`, `aria-label`) passes through to the element, `type` defaults to `button`, and `tabindex` to `0` (The Tab order, below). | The line-number gutter of a diff line that can be selected: a press selects the line and starts a drag across lines, and Enter or Space selects it from the keyboard. A line that cannot be selected draws the same cells in a plain span. |
| `TabStrip`, `Tab` | `TabStrip` is the `role="tablist"` track, a control tall, filled with the page color and framed by a 1px outline in the border color drawn over the 2px transparent border that insets its tabs; give it an `aria-label`, and place it inside its container's padding, since it is a control rather than a bar. `Tab` is one `role="tab"` segment on it: `selected` sets `aria-selected`, which fills the segment with the strip's lighter `--color-selected-segment` inside a full edge in `--color-border-control` and sets its label strong at the medium weight, as Radix's and Geist's segmented controls do, with no rule along any edge, and a resting tab brightens its label to the text color under the pointer, as a `RowAction` does. `Tab`'s `tooltip` is what it says under the pointer (Tooltips, below). Each tab takes an equal share of the track in the callout step, and `disabled` drops only the pointer cursor, so the strip holds its look while the caller freezes it. `variant`: `strip` (the default) is that tab, and `framed` the target of a tab its caller frames and paints as a grid in its own `role="tablist"`: it fills the grid's one cell, lays its label on one line and ends it with an empty box as wide as an `xs` control, and lays its `trailing` snippet, one `xs` control, over that box as a sibling of the button, and it sets no type or color of its own and rings its focus inside its edges. It borrows no track from the frame, since WebKit does not resize a subgrid's tracks when the label's text changes. `tabindex` defaults to `0` (The Tab order, below), and the app's tab bar hands each framed tab its own, so the bar is one stop. Everything else passes through to the element, and `type` defaults to `button`. | A mode selector at the top of a panel: Commit, Amend and Stash on the commit form. Framed, a repository's tab in the tab bar, with its close beside it. Pressing the close leaves focus and selection on the current repository when closing another one. The strip takes one Tab stop. Arrow keys move through repositories and group chips, and Tab leaves the strip for the new tab button. Repository names keep their width as the strip scrolls horizontally, with a soft fade on each edge that has more content. The held tab or group follows the pointer along the strip, and the neighboring tabs slide aside to show where it will land. The destination group’s rail extends under the held tab when the drop would add it to the group. At the trailing edge, leaning toward the group shows that extension, and moving farther out retracts it. Dragging a whole group carries its rail with it. A valid drop commits the resulting order and group membership in one update. |
| `ToastCard` | `tone`: `success` (the default) marks it with a green check, and `danger` with a red alert inside a red frame, plus the close glyph that shows a click takes it down, since a failure stays until then. The message keeps the text color in both, so the glyph says how it went to a reader who cannot tell the two colors apart. It is a card of body type on the raised surface dialogs and menus float on, it fills its row, and the whole card is the button, so the message is its accessible name. A message of several lines, as git's own error text often is, keeps its line breaks, and a word too long for the card wraps inside it. `from` names what the notice comes from, in the muted callout step over the message, for one the user would otherwise take to be about what is on screen. A message taller than a dropdown list may grow, such as a hook's whole output, stops at that height and scrolls. Everything else passes through to the element, `type` defaults to `button`, and `tabindex` to `0` (The Tab order, below). | A notice in the toast stack, dismissed by a click: the confirmation a push leaves, the error a failed command reports, which names its repository while another one is on screen. |
| `Dialog` | `title` names the box for assistive tech and is drawn as its heading. It is open for as long as it is mounted, so the caller shows it with an `{#if}` and takes it down from the cancel or submit it reports. `variant`: `modal` (the default) is centred on the raised surface over a backdrop and makes the rest of the app inert, Escape reaches the caller as the element's own cancel event, and a click on the backdrop closes nothing. It arrives over a backdrop that fades in, as Radix's and Primer's dialogs do, and so does a `window`; `size`, `sm` (the default) or `md`, is the width it may grow to before its content wraps. `palette` opens a modal search surface near the top of the window. Its search field leads directly into the results and keeps the focus while its arrow keys move the selection, so the palette is a `keyed-list` and lifts the selected option to the neutral key fill. Recent repositories, tracked files and fonts share the frame, field, and cursor treatment. `anchored` is not modal: it takes the width of the box its caller places, on the surface, with its children in a column and a muted callout heading, and what is around it stays live. It takes no `size`. Escape raises no cancel on a dialog that is not modal, so the caller closes it from its own Escape. Its heading keeps the 1.5 leading the rebase editor's title had before the primitive drew it, 18px where the callout step's own is 15px, an exception to the type rule above that keeps its pixels. `window` is modal and centred like `modal`, but keeps one size whatever it shows, `--window-dialog-width` by `--window-dialog-height`, held inside the viewport, so moving between its sections never resizes it. Its title is a level-2 heading in a title bar ruled under it, beside a ghost close button, so the section it shows heads itself at level 3, and `onclose` hears that button and Escape alike. It takes the focus itself on opening, so no control in it opens with a focus ring, and Tab moves into it from there. `sidebar` is a snippet laid at its leading edge on the surface color, ruled from the body, `--window-sidebar-width` wide, and its body scrolls inside the box. The box is out of the Tab order in every variant, since WebKit puts an open dialog in it, and draws no ring while it holds the focus itself, which it does when nothing in it takes the focus. `actions` is a snippet of the buttons that answer a `modal` or an `anchored` dialog, laid in a row at its trailing edge, so no caller lays its own. A dialog with a field to type a line in holds a `<form>`, whose submit button names it through `form`, so Enter submits it and an input method keeps its own Enter. Everything else passes through to the element. | A modal the user answers before going on: the text prompt behind a branch or tag name, the commit message editor. An anchored one is a form laid over the list it edits, which the user may leave for that list: the rebase editor's message editor, under its row. A window is Settings: its sections in a `SectionList` in the sidebar, the section on show beside it. |
| `SectionList` | `label` names the list for assistive tech. `sections` are each an `id`, a `name` and a lucide `icon`; `selected` is the section on show, and `onselect` asks for another, handing back the section itself. It is a `role="listbox"` that holds the focus and the arrow keys, which step to the next or the previous section and stay put at either end. It is a `keyed-list`, so while the focus is in it the section on show lifts to the neutral key fill, and the grey selected-row fill marks it otherwise. Each section is an `inset` `Row` with the `option` role, its icon before its name, which hands the focus back to the list. | The sections of a window as a source list, as macOS System Settings lists its panes: the Settings window's sidebar. |
| `SettingsGroup` | `title` is a heading over the group in the body step, semibold, in the strong text, which names it as a `group` for assistive tech; without one it draws none. Its children are `SettingRow`s, set on `--color-surface-group`, one step above the raised surface of the window it sits in, in a bordered box with the one radius, and ruled between rows. The box stands its rows in from its edges, so a rule stops where the rows' text does. | A run of settings that belong together, as macOS System Settings groups them: sharing's switch and its status, in Settings. |
| `SettingRow` | `label` in the body step at the medium weight in the strong text. `detail` is a snippet under it in the muted callout step; `leading` a glyph before it; `control` the switch or the value at the trailing edge, level with the label's line. `status` is a snippet under all of them that runs the row's whole width, under the control too, so a `StatusLine` there keeps its action at the row's trailing edge, a step clear of the control above it. Label and detail wrap anywhere, so a long name never pushes the control out. | One setting in a `SettingsGroup`: a switch with what it does while it is off, and how it stands under it. |
| `Switch` | `checked` is whether the setting is on, as the caller holds it: a press asks for the change through `onchange`, and the switch keeps showing `checked` until the caller changes it, so a change the caller asks about first never shows as made. `label` names it for assistive tech. `disabled` holds it where the state does not offer the change and draws it grey: the track in the muted tint ringed in the border color, the thumb in the disabled text color, and no accent. `busy` holds it while the change is under way and sets `aria-busy`, and keeps the look of where `checked` stands, with the progress cursor, since the status under it says what is happening. `disabled` wins over `busy`, so a switch the state does not offer stays grey through a step under way. Both say `aria-disabled` and keep the focus, as a `Button` does, since the switch's own press is what makes it busy. It is a checkbox with the `switch` role, so Space toggles it, drawn as a track and a light thumb that slides over the fast motion duration, at once where reduced motion is preferred. On, the track is `--color-accent-deep`, since the thumb falls short of 3:1 on the accent; off, it is the strong border color ringed in `--color-border-control`. | A setting that takes effect at once: Share this Mac's repositories. |
| `StatusDot` | `tone`: `on` (success), `off` (the subtle text color), `attention` (warning) for a state that is not right yet, or `fault` (danger) for one that stays wrong until the user changes something, each one flat 8px dot with no ring, or `busy`, the `LoaderCircle` the app turns for work under way, at 12px, in the accent, still where reduced motion is preferred. Every tone takes the 12px of the spinner, so the words after it hold still when the work ends. It is decoration, hidden from assistive tech, since the words beside it carry the state. | The dot a `StatusLine` or a `PaneMessage` draws before its sentence, and a machine draws before its name in the picker. |
| `Popover` | The surface of what opens over the app: the raised surface inside a 1px border-color frame, rounded, with the large shadow a dialog and a toast cast, so everything floating over the app stands at one height. `variant`: `menu` (the default) insets its items from its top and bottom edges only, so a `ListOption` runs to its sides, `panel` pads what it holds all round and stacks it with a gap, and `bar` lays what it holds in a row and leaves its padding to it. A bar floats on the content it acts on rather than over the app, so it casts the medium shadow, and it is the frame of a field it holds, so its edge steps up to `--color-border-control` while that field has the focus. Everything else, a `role`, an `aria-label`, a `tabindex`, passes through to its element. A `menu` and a `panel` fade in, and a `bar` is there at once, since its field takes the keys as it opens. The caller places it, in an element of its own that positions it, and sets the type its content reads in. Two attachments in `src/lib/ui/` do the rest for a surface a control opens. `hangsFrom(control)` on that element puts it under the control and keeps it there, inside the window, and gives it no more height than is left, so make the element a flex column and a `panel` scrolls inside its frame. `dismissible(close)` closes it on Escape and on a press outside, and goes on an element that holds the control too when that control also closes it. Where the focus was inside, the caller gives it back to the control. The platform's own popover and anchor positioning would do both, and macOS 13 ships neither. `src/markup-classes.test.ts` fails the medium and large shadows, as utilities or as tokens, in a component outside `src/lib/ui/`. | The refs a hovered pill lists in the graph, the updates panel, and as a panel a tab group's editor; as a bar, the selection's Comment button, the merge editor's conflict chooser and the floating finder. |
| `Progress` | `value` is how far the work has come, from 0 to 100, and `label` names the work for assistive tech, which reads it as a `progressbar` with that value. `shape`: `bar` (the default) is a 4px pill track across the width it is given, in the muted tint inside a 1px ring in the border color, filled in the accent from its leading edge, and `ring` is a 14px circle of the same two colors that sweeps clockwise from the top, for a control's glyph. The bar is the platform's `progress` element, so assistive tech reads its role and value from the element itself rather than from ARIA a div would carry, and its `<style>` clears WebKit's own grey from `::-webkit-progress-bar` and paints `::-webkit-progress-value` in the accent. It takes a number only: work with no measure of how far it has come turns the app's spinner, `StatusDot`'s `busy` or `LoaderCircle`, instead. | The download of an update, as a bar in the updates panel and as a ring in the toolbar's update button. |
| `FoldChevron` | `open` is whether the fold it leads is open: lucide's `ChevronRight`, turned a quarter to point down while it is, at 12px with lucide's stroke, in the color of what is around it. It turns over the fast motion duration, as `Disclosure`'s does, or at once where reduced motion is preferred. It is decoration, hidden from assistive tech, since the fold's own control carries `aria-expanded`. The caller places it and sets its color. `src/markup-classes.test.ts` fails an `{#if}` that swaps lucide's down and right chevrons. | The fold of a section of branches, a directory in the file tree, the staging panel's sections, a diff's file header, the archived reviews and the fold bars over a review's threads, groups and files. `Disclosure` turns its own chevron as its `details` opens. |
| `StatusLine` | `tone` is the `StatusDot` before the sentence, its spinner while a step is under way. Its children are the one sentence saying how something stands, in the text color of the callout step, and it is the `status` live region, so a change is read out. `action` is one control at the trailing edge, centred with the dot on the sentence's first line however many lines the sentence wraps to; a `sm` button overhangs that line evenly. `more` is a snippet under the sentence in the muted callout step, its text in line with the sentence's, which runs under the action too, so a long cause or a command keeps the whole width: the reasons, a `Disclosure` holding the raw cause. With no children it says nothing: it keeps its status region mounted, empty, visually hidden and out of the layout, so a caller that keeps it mounted has the region in place before its first sentence, which screen readers then read out as a change; `tone` is left out then. It draws no frame and no fill, so it sits in a `SettingRow`'s `status` or alone. | How sharing stands, with the one step that brings it back: Restart, Finish Setup, Open Login Items…, Copy Command, Try Again. |
| `PaneMessage` | Its children are the one sentence a pane shows in place of its content, centred in the room the pane has. `tone` is the `StatusDot` before the sentence: `busy` while the content is read, which comes into sight only once the read has taken half a second unless the pane already said something, `fault` when it could not be, another tone for a pane that waits on something the dot describes, and none where the pane waits for the user to pick something or has nothing to show. A `fault` is an `alert`, any other tone a `status`, and no tone announces nothing. `cause` is the raw reason under the sentence, muted, while the sentence of a `fault` takes the text color. `actions` is a snippet of buttons under both, outside what is announced. A pane that has to explain why it is empty, or offer the first step, takes `EmptyState` instead. | A diff, a commit, the graph, the merge editor or a review that is loading or failed, a view's code that is, and a pane with nothing picked. |
| `EmptyState` | `title` is the heading that says what is missing, in the title step, and names the region it heads. Its children are the paragraphs under it, muted, that say what would fill the pane. `icon` is a snippet holding a 16px glyph, drawn over the heading in a small raised box, and `actions` a snippet of buttons under the paragraphs. It is a left-aligned column centred in the room its parent has. | A repository without a review, a review without comments, a file with no changes to show. |
| `Disclosure` | `label` is what the folded content is about, in the muted callout step, led by the 12px `ChevronRight` the app's folding lists use in place of the platform's triangle, which turns a quarter over the fast motion duration as it unfolds, at once where reduced motion is preferred. The label takes the text color under the pointer and the accent focus ring; a press on it unfolds its children under it, in line with the label's text, and folds them again. It is a `details` element, so the keyboard and assistive tech work as the platform's. | Content the user asks for rather than reads every time: About sharing, and the Details that hold the raw cause under a status. |
| `Splitter` | `variant`: `pane` is the strip between two panes laid side by side, `column` the one straddling the trailing edge of a table's header cell and `column-leading` the one straddling its leading edge, for a column held to the end of its row, all moving left and right and drawn in the muted text color under the pointer. A column's handle draws a short tick centred in the gutter between two labels and runs the header's full height only under the pointer. Every column of the table keeps one inset each side of its content, in its header cell and in each of its rows, so the tick stands midway between any two labels and each label stands over what its column holds. The header cell that holds a handle fills the header's height and does not clip it; `bar` is the strip across a panel between two parts stacked in it, moving up and down. `value`, `min` and `max` are the size in pixels of what it resizes and the limits that size moves between, told to assistive tech in whole pixels; leave `max` unset where nothing caps it. `onstep` reports the 8 pixels an arrow key along its axis moved it, positive to the right or down, and the key reaches nothing above it. `ontoggle`, on a `pane` only, takes Enter, which closes the pane it resizes or reopens it at the width it had, the window-splitter key, and a held Enter toggles once; leave it unset where the pane cannot close, and Enter reaches what is above it, as it does on a column or a bar. `fixed` draws the same strip as a line and no control, for a state in which nothing can be resized; it takes no `value`, `min`, `onstep` or `ontoggle`. It is a `role="slider"` in the Tab order, so it requires an `aria-label` naming what it resizes, and it draws its focus ring inside its own strip. Everything else (`onmousedown`, `ondblclick`, `hidden`) passes through to the element, except `onkeydown`, which it keeps for the arrow keys, and for Enter where it takes `ontoggle`. | The handle between two things that share a width or a height: the sidebar and the detail pane against the graph, a column of the graph or of the rebase editor, the rebase form in the staging panel. The caller starts the drag from the press it is handed and resizes by the step through the limits that drag has, and a key press stores what a drag's release stores. |
| `HitArea` | It fills the box its caller places it in and paints nothing. `cursor`: `pointer` or `context-menu`, and unset it keeps the cursor of what is around it. `shape`: `pill` rounds it fully and `row` takes the small radius, so the pointer follows the corners of what it covers, and unset it is a square box. It requires an `aria-label`, and its children, where it has any, keep the alignment of text outside a button. Its `tabindex` is `-1` and the caller cannot change it, so it stays out of the Tab order, and what it does must be reachable another way. `role`: unset it is a button, and `menuitem` is one action in a menu. Everything else (`onmouseenter`, `onmouseleave`, `oncontextmenu`, `ondblclick`, `onfocus`) passes through to the element, and `type` defaults to `button`. | The pointer's target over something drawn elsewhere: a ref pill and its `+N` badge in the graph's svg, each inside a `foreignObject` laid over the shape, and each ref in the two popups a hovered pill opens, the list of a commit's refs and the full name of a ref the column cut short. The message of the uncommitted-changes row, a label for the commit form's Summary field, which a press focuses. A press gives it the focus, so a caller whose list holds the keys hands the focus back from `onfocus`. |

A rule has to be global when what it styles is put in the page outside a
component's own markup, as `{@html}` and the tooltip are, or when components of
several files draw it. It goes in a stylesheet beside its feature's modules, such as
`src/lib/diff/marked-lines.css`, and `src/app.css` keeps what the whole page shares and
imports every other stylesheet. `src/app.css.test.ts` fails one it does not import,
since the class guard would vouch for classes the app never loads.

A `<style>` block in a component is for what a utility cannot say: keyframes,
the graph's painting, a selector over structure (`:has`, a descendant of a
state class). It reads tokens through `var()` and the Biome plugins hold it to
that. A button, a row, a chip or a panel written in scoped CSS is a copy of a
primitive waiting to drift from it: look in `src/lib/ui/` first, and add the
variant there.

### The Tab order

Tab reaches every control. WebKit walks past a button, a switch, a radio or a link
that names no `tabindex` unless the system's keyboard navigation is on, so each
primitive names one, `0` by default, and a caller writes none. A click focuses a
button that names one too, as it does on Windows.

A list, a tree, the commit graph and the tab bar are each one stop, and the arrow keys
move inside them. An entry of one is out of the Tab order: a `Row` with a `role` and an
option take `-1` themselves. A control inside an entry, such as the SHA on a graph row,
is given `tabindex={-1}`, and the entry's menu offers what it does.

### Wording

The app says one thing one way, so each kind of text has one form.

- A `Button` with words, a menu entry and a dialog's title are in title case. Only
  an article, a conjunction or a short preposition stays small between the first
  word and the last, as in "Compare with Selected Commit". The name of a branch, a
  remote or a file inside a label keeps its own case.
- A label that asks for more before it acts ends in "…", the one character.
- A link, a tooltip, a field's label, a switch and a heading in a pane are
  sentences, so only their first word and names take a capital.
- A failure opens with "Could not" and the verb, as in "Could not copy the
  message". `errorMessage` and `reportErrorToast` take nothing else, since their
  `CouldNot` type refuses it. What git, a hook it ran or libgit2 printed comes
  after that, without the `fatal:` and the hints git adds for a terminal, since it
  never says what the user asked for. A sentence of Trunk's own stands alone. Where
  a heading or a sentence already says what failed, `reasonOf` gives the cause
  alone.
- A control that does the failed work again says "Retry" and nothing more,
  because the text beside it names what failed.

`src/wording.test.ts` holds every button, menu entry, dialog title, tooltip and
failure to these, and what the backend says to "Could not". A button that draws
words another file passes in takes them through a prop named `submitLabel`,
`confirmLabel`, `backLabel` or `okLabel`, and a component that takes a dialog's
title ends in `Dialog` or `Palette`, which is how the guard finds them.

### Asking first

An action that cannot be undone asks first, wherever its control stands, and its
question ends "This cannot be undone."

- A question about something in a menu, a tree or a whole view is a system dialog,
  opened with `ask`. The function that sends the command asks as well, as
  `deleteReply` does, so no control can leave the question out.
- A delete of a whole card or list entry asks inside it, on `--color-danger-bg` with
  a `CancelConfirm` whose tone is `danger`. The question takes `asksInPlace`, which
  scrolls it into view, since it can open below the edge, starts it on Cancel, and
  gives Escape to it alone. The component that draws the question is the one that
  sends the command, as `ThreadDeleteBar` is.

### Tooltips

Text that explains a control, or spells out a name cut short, shows in the app's
own tooltip (`src/lib/tooltip/tooltips.ts`) and never in the browser's `title`, whose delay
cannot be shortened and which a keyboard never opens. A primitive takes the text as
`tooltip`. An element a component writes itself carries it in `data-tooltip`, with
`data-tooltip-shows="when-cut"` where it repeats a name in full, so a name that fits
shows nothing. `{...exactDate(seconds)}` puts the exact time on a relative date.
Prose rendered from Markdown takes `proseTooltips` (`src/lib/tooltip/prose-tooltips.ts`),
which says where a link leads and what a changed picture shows.

It shows once the pointer has rested on the element or the keyboard has brought the
focus to it, save on a field, whose text it would cover, and a press hides it. While
it shows it is the control's accessible description. It is never the accessible name,
so a control with only an icon carries an `aria-label` as well.

`src/markup-classes.test.ts` fails a `title` on an element, and a control in
`src/lib/ui/` refuses one in its type. It also fails a `data-tooltip` on an element
of the `contents` class, which has no box, so its tooltip would open in the window's
corner, and a tooltip that is its element's own text with no `data-tooltip-shows`.

### The catalog

`src/lib/ui/Catalog.svelte` draws every token in `src/tokens.css` but the author colors and
every primitive on one screen, from the samples in `src/lib/ui/catalog/`: color roles, graph
lanes, the spacing scale, the type steps and weights, radius and elevation, then each
primitive in every variant and size, with its disabled and pressed states. It reads the
token names from `tokens.css` itself, so a new color, lane or space token appears without an
edit. Nothing in the app mounts it. The visual suite captures it as its `catalog` baseline,
with the text masked, so a change to a token or a primitive's paint fails `just visual`
before any screen that uses it does (`docs/visual-regression.md`, The design catalog). To
see it, start `bunx vite` and open `/tests/visual/page/catalog.html`.

The same suite walks the catalog with Tab. It fails a stop whose focus
draws the browser's own ring, or draws none of a 2px solid accent outline, an accent
shadow, or the neutral key fill a `keyed-list` gives its selected entry while it
holds the focus, and a control the walk never reaches. A field the user types into fails instead when it draws an accent ring, or
when its own frame does not step up to `--color-border-control`. A sample whose
focus mark belongs to its caller, a `bare` field or a `PaletteField`, is
`inert` in the catalog. The ring's color is set on every element in `@layer base`
in `src/app.css`, so a control's color transition never fades its ring in from
the text color, and a primitive's focus classes switch the ring on.

### Adding a primitive

1. Write its test first in `src/lib/ui/<Name>.test.ts`, with `@testing-library/svelte`: its role and name, the events it reports, and what each prop and state changes in the DOM it renders. Leave the box, the frame and the fill it has at rest to its section of the catalog, since the catalog's picture fails when one of them changes. Assert a class only where that picture cannot show it: a hover or a focus, a cursor, a transition, the color and weight of text, which the capture masks, and a shadow's blur, which the comparison lets drift.
2. Build it from utilities. Keep each class string in a `const` in its script, as `Button` does: `src/markup-classes.test.ts` reads those bindings, so a class the theme cannot generate fails there.
3. Document it in the table above, and add a section to the file of `src/lib/ui/catalog/` whose samples it belongs with, showing every variant, size and state, each label carrying `data-catalog-text`, and any primitive that draws a label from a prop wrapped in `data-catalog-labels` (`docs/visual-regression.md`, The design catalog). The catalog baseline then differs. Accept it with `just catalog-accept "<reason>"` when the user directed the change, once you have checked the new picture as `docs/visual-regression.md` says under Accepting a change.

## Guards

`scripts/biome/scoped-focus.grit` refuses `:has(:focus-visible)` in a component's
`<style>`. Svelte scopes the pseudo-class to the elements the component writes, so
the focus of a control a primitive draws never matches it. Write
`:has(:global(:focus-visible))`.

Five more Biome plugins in `scripts/biome/` state, per property, the forms a value may
take. Each is an allowlist: a value that is not on it is reported as an error
pointing at this document.

| Plugin | Properties | Accepts |
|--------|------------|---------|
| `tokens-color.grit` | `color`, `background`, `background-color`, `border-*-color`, `outline-color`, `text-decoration-color`, `caret-color`, `accent-color`, `fill`, `stroke` | `var(--...)`, `transparent`, `currentColor`, `inherit`, `none`, a `color-mix(in oklch, ...)` of those, a `linear-gradient` whose stops are those. |
| | `opacity` | `0`, `1`, `var(--...)`, or a `clamp(0, calc(...), 1)` of one. |
| `tokens-type.grit` | `font-size` | `var(--...)`, `inherit`, `0`, or an `em` (prose scales to the text it wraps). |
| | `line-height`, `letter-spacing` | `var(--...)`, `inherit`, `0`. |
| | `font-weight`, `font-family` | `var(--...)`, `inherit`. |
| | `font` | `inherit` only. The shorthand hides the scale. |
| `tokens-length.grit` | `padding*`, `margin*`, `scroll-padding*`, `scroll-margin*`, `gap`, `row-gap`, `column-gap`, `inset*`, `top`, `right`, `bottom`, `left`, `text-underline-offset` | Up to four of: `var(--...)`, a `calc()` built only from `var(--...)`, unitless numbers and operators, `0`, `auto`, a percentage, an `em`. |
| | `width`, `height`, `inline-size`, `block-size`, the `min-` and `max-` form of each, `flex-basis` | One of: `0`, `auto`, `none`, a `*-content` keyword, `1px`, a percentage, an `em`, `ch`, `lh`, `vh`, `vw` or `cqi` length, `var(--...)`, or a `calc()` built only from `var(--...)`, unitless numbers, percentages and operators, which may end in the `+ 1px` or `- 1px` a rule adds. A size off the 4px grid keeps its pixel as a fraction of the unit, `calc(3 * var(--u) / 2)` for a 6px dot, rather than moving. |
| | `border`, its four sides, `border-block`, `border-inline` and their `-start` and `-end`, `outline` | `none`, `0`, or `<N>px solid|dashed <token color>`. |
| | `border-radius` and the radius of each corner | `var(--radius)`, `var(--radius-pill)`, `50%`, `0`, up to four of them. |
| | `box-shadow` | `none`, or layers that are each a `var(--...)` or offsets with a token color. The 1px rule along an edge is one of the two hairline tokens. |
| `tokens-motion.grit` | `transition`, `animation`, and the `-duration` of each | Anything that writes no time of its own: `none`, or a duration read as `var(--...)`. |
| `tokens-layer.grit` | `z-index` | `var(--...)`, `auto`, or one digit, which orders the parts of one pane. |

A `var()` with a fallback, `var(--x, 12px)`, is not on any list: the fallback is a
value nothing on the scale vouches for. A `--custom-property:` declaration is never
matched, so `src/tokens.css` passes every plugin, and `src/markup-classes.test.ts`
fails one anywhere else that writes a `px`, `rem` or `pt`, which a rule reading it
through `var()` would hide.

`scripts/biome/tokens.test.ts` runs each plugin over a good and a bad fixture in
`scripts/biome/__fixtures__/` and over a Svelte component, and fails if a plugin
stops firing, fires on a compliant form, or fails to compile. A plugin that does
not compile is reported by Biome as an info and would otherwise pass silently.

A plugin is enabled in `biome.json` once no stylesheet under `src/` trips it. To
measure, write a `biome.json` listing that plugin alone, the way the test does,
and run `biome lint --config-path <that dir> src`.

`tokens-color.grit` is on, with Biome's own `style/noHexColors` beside it, so
a hex literal fails even in a property the plugin does not list. `tokens-type.grit`
is on. It reads `<style>` blocks and stylesheets, not a `style="..."` attribute in
markup or a style string built in TypeScript, so Biome's `style/noInlineStyles`
is on beside it, as an error, and refuses the attribute itself. A static value
goes through a utility or a `<style>` rule, where the plugins read it, and a value
computed at runtime goes through a `style:` directive, which the rule leaves alone
and `src/markup-classes.test.ts` keeps honest by failing a directive that sets a
literal. The same test fails a `style:font-size` or a `style:font-weight` with any
value, since a size or a weight picked in a script reaches no plugin. `tokens-length.grit` is on, so a length a `<style>` rule states as a
literal fails there, inside a `calc()` or a fallback included, apart from the
pixel counts the table above names.

`src/properties.css.test.ts` fails a `var(--name)` in a component, a stylesheet or a
module that no stylesheet declares, and an `@property` registration in
`src/properties.css` counts as the declaration. It stands in for Biome's
`nursery/noUndeclaredCustomProperties`, which finds the same names and took 19.7 of
the linter's 20 seconds on an M5 Pro with Biome 2.6.8. A name built from an expression
in markup is outside its reach, so a property is read by its literal name in a
stylesheet rule, as the commit list's six column widths are in `CommitGraph.svelte`'s
`<style>`, and the same test demands the registration of every property a `style:--`
directive hands off.

`src/markup-classes.test.ts` holds every component to the guards of the markup. Each
guard is a file of its own under `src/__tests__/helpers/markup-guards/`, beside a test
with examples of what it finds and what it leaves. The sweep parses every component with
Svelte's compiler, loads `theme.css` into Tailwind's design system, and fails a
class attribute or class directive on any word nothing vouches for. A word is
vouched for when Tailwind generates CSS for it under the reset, when a stylesheet
declares it (the component's own `<style>`, `:global` included, or any
`src/**/*.css`), when a `.ts` file under `src/` or `tests/` or the component's own
script selects it, or when it is one of Tailwind's `group` and `peer` markers. An
arbitrary value (`text-[11px]`, `h-(--row-h)`) fails outright: declare a token and
map it. A word built from an expression is enumerated where the parser can see the
values: a literal, a template, a conditional, an `&&` or `??`, an array, an
object's keys, a `const` the component's own script binds, and a lookup into a
`const` object, which yields every value it holds. Past that, only the word's
static prefix is checked against the declared classes. The same
test fails a `style:` directive whose value is a literal, because a constant belongs
in a stylesheet rule where the token plugins read it; a `style:--name` directive
is the runtime hand-off and passes. It fails a class that sets what Tailwind's
reset has already set, such as `m-0`, `border-0` or a list's `list-none`, since it
changes nothing and reads as if it did. It fails a bar, an element at the height of
`--bar-h`, `--row-h` or `--topbar-h`, that draws its edge with a border: the border
takes its pixel out of that height and moves the text off the middle, where
`shadow-hairline` paints inside the box and takes none. The same test fails a control drawn in a
component outside `src/lib/ui/`: a raw `<button>`, an element whose `role` can be
`button` or `tab`, a `<svelte:element>` whose `this` can be `button`, a
`<summary>`, a `<details>`, a `<progress>`, a `<select>`, a `<textarea>`, and
an `<input>` of any type but `hidden`, one with no `type`, an empty one and one
whose `type` the parser cannot enumerate included, so a type the list has not
met fails until someone decides it. A `<svelte:element>` whose `this` can be one of those
elements or such an `input` fails the same way. A `role`
or a `this` written as an expression is enumerated the way a class word is, and
one the parser cannot enumerate, a prop or a `$derived` value among them, fails
too, since it can be either. A `role` handed to a component is that component's
to draw and is not judged. A control drawn there in scoped CSS passes every other
guard while it drifts from the primitives.

The same test fails a rule on a class alone whose every declaration a utility
says, because the class then names nothing the utilities would not, and its reader
has two places to look. What a utility says comes from the CSS Tailwind generates
over `theme.css`, so a new token brings its utilities under the guard. The test
lists the rules that stay, each on an element where another rule outside a layer,
or in `Row` another utility, sets the same property: a utility loses to the first
and ties with the second. A `text-*` step sets its line height too, so text that
wraps, or that gives its box its height, names its leading beside the step.

The same test fails a rule in a component's `<style>` outside `src/lib/ui/` that
reaches through `:global()` into a primitive's `textarea`, `input`, `button` or
`dialog` and sets how it looks: its color, caret, type, fill, shadow, outline,
border color, radius or opacity, or anything on its placeholder or its selection.
A caller places, sizes and insets a primitive's element, and the primitive owns
how it looks, so a site that needs another look adds a variant. Where a caller
draws the frame a primitive sits in, as the find bar and the comment editor do,
the frame steps up itself while the field has the focus, from a `:has(:focus)`
rule on the frame.
A rule in a global stylesheet under `src/` that styles a primitive's element sits
in `@layer base`, because Tailwind layers the primitive's utilities and an
unlayered rule beats every layered one. As a layered default it gives way to the
primitive's states, as the placeholder color does to a disabled field's grey. The
same test fails such a rule outside a layer.

The same test fails anything inside an svg `foreignObject`, the frame included,
that WebKit paints through a layer of its own: an opacity, a transform, a filter,
a `position` other than static, an animation, and the rest of the properties its
`LAYERING` set lists, whether a utility, a class a stylesheet styles, a `style`,
an attribute or a Svelte transition writes it. At a page zoom other than 1 WebKit
paints that layer at its unzoomed size and place and never erases it, so a pill's
label drifts off the pill and leaves copies behind. A component placed there is
read whole, and a class, a style or a component the parser cannot read fails too.
Fade such content through its colour, as the ghost pill's label does with
`color-mix(… transparent)`, or put the opacity on a `<g>` around the frame.

The same test fails a status region that arrives with its words: a `role="status"`
or an `aria-live` inside an `{#if}` or an `{#each}`, or a `StatusLine` or
`ListMessage` there that always has something to say. A screen reader reads a change
in a region it already knows, so one that enters the page already filled may never be
read. Keep the region mounted and give it its words later, which for those two
primitives means `children={said ? words : undefined}`. An `alert` is read as it
arrives, so it may come and go, and a `PaneMessage` takes the place of a pane.

The same test fails a press heard on the whole page, an `onpointerdown`, an
`onmousedown` or an `onclick` on `<svelte:window>`, `<svelte:document>` or
`<svelte:body>`. A surface that closes on a press outside it takes `dismissible`,
which also hears Escape and stays quiet in a tab in the background.

The same test fails a box that hides the overflow of text a user can select, a
`data-prose` or a `data-code-line`, through `overflow-hidden` or a rule in the
component's `<style>`, on the text itself or on an element around it or inside it.
A hidden box is still a scroll container, so a selection extended past its edge
scrolls the text out of view and no scrollbar brings it back. `overflow-clip` cuts
the same edge and never scrolls. The test reads one component at a time, so it does
not see a box in one that holds the text of another.

A scroller holds what is placed absolutely in it, `sr-only` text included. Placed
from a box further out, that text makes the outer box taller than it shows, and a
press or a focus in the scroller slides the box and its headers out of view.
`src/app.css` positions every scroller an `overflow-*` utility makes. The same test
fails a rule in a stylesheet that sets `overflow` to `auto` or `scroll` where that
stylesheet gives the class no `position`.

The same test fails a `focus()` on a `listbox` or a `tree` that does not pass
`preventScroll`. The browser scrolls what takes the focus into view, so a list taller
than its pane jumps as a pressed row hands it the focus. The press then ends on
another row and opens nothing.

The same test fails text cut at its start any other way than with `cut-front`: a
`direction: rtl` in another rule, a `dir="rtl"` in markup, or a `<bdi>` inside a
`cut-front`. Around an element that isolates the whole text, the WebKit that macOS
ships draws the ellipsis over the letters, and the one Playwright builds does not,
so `just drive-native` holds the drawing to account rather than `just visual`.

The same test fails a class that fades a disabled control, a
`disabled:opacity-*` among them, because a control the state does not offer
greys.

The same test fails a `disabled` on a `Button`, a `RowAction` or a `CancelConfirm`
that reads work under way, such as `busy`, `running` or `saving`, because it greys
the control at once and work that ends within a few frames flashes it. Hold such a
control with `held`. The guard knows that work by those names, so it does not see it
under another one.

The same test fails `text-text-disabled` on an element outside `src/lib/ui/`,
unless the element is hidden from assistive tech, as a separator is. That color is
2:1 on the page, too faint for text a user still reads or presses.

The same test fails a widget that ARIA wants a name on and that takes none from
its text, a `listbox`, a `tree`, a `menu`, a `dialog` or a `slider` among them,
unless it has an `aria-label` or an `aria-labelledby` or spreads its caller's
attributes. Without a name a screen reader says "list" and leaves the user to guess
which of the screen's lists the focus is in.

The same test fails a glyph drawn at a numeric `size` off the icon scale, 12
inside small or callout text, a chip and a pill, 14 on a control or a row and
16 standing alone, and a `strokeWidth` on any glyph, since lucide draws every
icon at one stroke. A glyph that holds another role is listed in the test with
its reason: the graph's ref pill lays out its width from `ICON_WIDTH`. `Avatar`
takes a numeric size and draws no glyph.

The same test fails a glyph that names a size inside a primitive that sizes the
glyph it holds, and one that names none anywhere else, which lucide would draw at
24. `src/lib/ui/glyph-sizes.ts` holds the two sizes the primitives set, and a new
primitive that holds a glyph sets one of them and joins `GLYPH_OWNERS` in
`src/__tests__/helpers/markup-guards/icons.ts`.

The same test fails a state drawn as a bar along one edge of a box: an inset
shadow offset on one axis in a state color, the accent and its kin, the status
hues, a diff's add and delete or a lane, unless the layers listed with it draw
the opposite edge too and so frame the box; one side's border in a state
color in a `<style>` rule or a stylesheet; and an element whose classes give one
side a border width and the border a state color. Mark a selected, pressed or
flagged element across its whole box, with a fill, a tint or a full ring. The
test lists the one-edge marks that are not a state drawn along a box: a diff
line's add and delete gutter and the rendered-markdown rail, which stand beside a
tint and keep the change readable in grayscale.

The same test fails the accent on a hover or a selection: a class whose
variants include `hover`, `aria-selected`, `aria-pressed`, `aria-current`,
`data-highlighted` or `data-selected` and whose utility paints in the accent or
`on-accent`, and a declaration in the accent under a `:hover`, an ARIA state, or
a class named for the selection, the cursor, the current entry or a pressed one,
in a `<style>` rule or a stylesheet. An outline is the focus ring's and keeps the
accent. The test lists by name the controls the accent fills at rest, which
deepen their own fill under the pointer: the `primary` button and the `accent`
chip.

The same test fails a `@keyframes` that turns something, in a component's
`<style>` or a stylesheet under `src/` other than `src/app.css`, because work
under way turns the app's one spinner, `animate-spin`, whose keyframes
`src/app.css` declares.

Biome's a11y rules read the same components, so a pointer or key handler on an
element that is no control, a `<div>`, a `<span>` or an `<svg>`, fails `just
quick`. Hand the press to a primitive, or to `HitArea` where the thing pressed is
drawn by something else.
