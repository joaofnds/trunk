# Visual regression suite

`just visual` renders the real application in Playwright's WebKit, in a page with a layout
engine, which every other suite lacks. It is part of `just check` and has its own CI job,
`Visual Baselines`, on `macos-latest`. It holds two kinds of test:

- **A picture** compares a capture with its committed baseline in `tests/visual/baselines/`:
  the graph column of the repositories four of the fixture crate's cases build, the design
  catalog, and the staging panel's footers. Only João accepts a changed
  baseline, the catalog's excepted (Accepting a change).
- **A measurement** reads a position, a size, a computed style or a selection from the page and
  asserts it, as `tests/visual/tab-strip-look.test.ts` does. It keeps no image.

Write a measurement for a new layout, drag or selection behavior, since it says what must hold
and needs nobody to accept it. Write a picture only for something whose look is the point and
that no sentence describes. Before either, ask whether jsdom can show it, since a test beside
the component is faster.

A measurement starts from `SuiteHarness` in `tests/visual/harness.ts` and opens a scene, such as
`tabStrip` in `tests/visual/tab-strip-driver.ts`. What a scene needs to read or press belongs in
its driver.

The pictures exist because every other graph suite runs without a layout engine. The render
goldens compare SVG markup, in which an erased rail and a drawn one are identical, and every
one of them stayed green over a graph that was empty on screen (reverted in `409d34b3`).
A green render golden is not evidence the graph draws.

Why it is built this way, what gets a baseline, and how far a pixel may drift before it
differs are in
[decisions/2026-09-26-visual-regression-baselines.md](decisions/2026-09-26-visual-regression-baselines.md).

## Running it

```bash
mise exec -- just visual
```

Name test files after it to run only those, such as `tests/visual/catalog.test.ts`. The recipe
builds `app_host` and the `fixtures` binary, then runs
`vitest --config vitest.visual.config.ts`. It needs Playwright's WebKit, which no recipe
installs, so `just check` fails at the suite's setup on a machine without it. Install it
once:

```bash
mise exec -- bunx playwright install webkit
```

Each test file captures on as many pages at once as vitest runs its tests at once: one fewer
than the machine's cores, and at most five (`tests/visual/captures.ts`). `TRUNK_VISUAL_PAGES`
sets the number for both.

The run's global setup (`tests/visual/global-setup.ts`) builds the pages once, as the macOS
release builds the app, and serves them from memory. It is the only check that runs the whole
app in the shape that ships: Svelte's production output, minified into one classic script and
one stylesheet. The build is a process of its own (`tests/visual/page-build.ts`), because Vite
and its plugins read what they build for from the environment, and vitest's asks them for a
test build.

The app in the page takes the day to be 2026-09-01, so a relative date never changes. The
page's boot file, `tests/visual/page/boot.ts`, hands it that day along with the browser's own
timers. Playwright's `page.clock` sets the day as well, but it also replaces the page's
animation frames with timers, and a wait for a painted frame then ends before anything is
painted.

## The design catalog

`src/lib/ui/Catalog.svelte` draws every token in `src/tokens.css` and every primitive in
`src/lib/ui/` on one screen (`docs/design-system.md`). Nothing in the app mounts it. The
suite captures it as `catalog`, so a token or primitive that changes paint or geometry fails
here before any screen that uses it does, and a reader can see the system whole.

`tests/visual/catalog.test.ts` opens `tests/visual/page/catalog.html` through its own
`CatalogHarness`: one WebKit page on the run's page server, with no `app_host` and no fixture
repository, since the catalog binds to nothing. vitest runs it in parallel with the graph
file, so it adds well under a second to the suite. Its page takes one capture of the catalog
and discards it before the test, as each graph page does below. The same file walks the
catalog's focus marks from the keyboard, as `docs/design-system.md` (The catalog) says.

The capture masks every element carrying `data-catalog-text` with Playwright's mask color,
solid magenta. A primitive that draws a label from a prop, such as a dialog's title or a
setting row's label, has no element the catalog can mark, so the catalog wraps it in
`data-catalog-labels`. Inside one, the capture also masks each `h3`, `h4`, `summary`, and
each span that holds text and no element. An empty span there, such as a switch's thumb
or a status dot, is the primitive's paint and stays drawn. A busy button's label goes
unmarked, since the capture shows the spinner that took its place and a mask would cover
it. GitHub's `macos-latest` runner draws text up to 36 levels away from this Mac
(the Text bullet under What it does not cover), so a baseline that held glyphs would fail on
CI for every run. Masked, the baseline pins the tokens and the primitives' size, shape and
color, and each masked label is sized by its layout cell rather than by its text, so a font
metric change moves nothing in the type, color or spacing sections. A button's width is its
label's advance width, so a change to the system font's metrics would move the right edges
in the Button section; that is the one place text metrics still reach the capture.

To look at the catalog in a browser, start the dev server and open the page:

```bash
mise exec -- bunx vite
```

Then visit `/tests/visual/page/catalog.html` on the port it prints.

## The staging panel footers

`tests/visual/staging-footers.test.ts` captures the footer the staging panel draws under a
stopped rebase (Continue Rebase, Skip and Abort) and the one it draws under a stopped merge
(Commit Merge and Abort Merge), each with the detail pane stored at its 200 px floor, where
their buttons have least room. jsdom lays nothing out, so this is the one check that sees a
button run past its cell or out of the panel, which both footers did at that width before
they were given room to wrap.

The merge capture opens `nested-conflict`, which `10-nested-conflict` builds stopped
mid-merge. The fixture crate has no verb that stops a rebase, so the rebase capture opens
`03-conflict-merge` from `01-commit-message` and has the app rebase `main` onto `feature`
through its own `rebase_branch` command, which stops on the line both branches change. The
capture waits for the footer to draw, not for the command.

Each capture draws the footer's text transparent through the screenshot's `style` option,
since the runner draws glyphs further from this Mac than the tolerance (the Text bullet under
What it does not cover). The text still lays out, so a label that grows still widens its
button and moves the capture, as a font metric change would.

The file sets up its own harness, which builds only those two cases and `kitchen-sink`,
and warms its pages up as the graph file does.

## A capture differs

A difference is a suspected break until someone has looked at it. A pixel inside a fill or
along a straight line differs when any of its four channels (red, green, blue, alpha) is one
level of 255 from the baseline's, and any other pixel, such as the soft edge of a curve, when
one is more than 24 levels away. The failing test names the repository and the number of
differing pixels, and writes two files to `tests/visual/differences/` (gitignored):

- `<name>.capture.png`, what the app drew this run;
- `<name>.difference.png`, the baseline dimmed to grey with every differing pixel in red.

A capture with no baseline writes only `<name>.capture.png`. Each run empties the directory
before it starts, so every image in it comes from the last run.

In CI the same directory is uploaded as the `visual-differences` artifact.

Look at the difference image first. If the change is not intended, it is a defect: fix the
code, not the baseline.

A capture sets no deadline of its own, because how long a runner takes to draw says nothing
about what it draws. Each of its waits ends when the page shows what it waits for,
or when vitest abandons the test at its 20-second timeout, which stays as the guard against a
page that never draws. That failure carries a note listing the host commands and the files the
page still waited for, and the error output says what the page showed. The page then closes,
which ends whatever the test was waiting for in it, and the next test gets a new one, so one
abandoned test does not fail the ones after it. A runner that takes over 20 s on one capture
still fails.

Before any test runs, each page captures `kitchen-sink` once and discards it, because on
GitHub's runner a page's first capture takes three to four times as long as a later one, and
the pages take their first at once. A warm-up capture that fails is ignored, and that
repository's own test takes it again and reports the failure.

Setup, warm-up included, must finish inside vitest's 60-second hook timeout, and each of the
warm-up's waits ends at Playwright's 30-second default. vitest abandons a setup that outruns the
timeout without telling it, so the suite's teardown stops it: the fixture builds are ended,
their repositories are deleted once the builds have exited, and then whatever else the setup
opened is closed.

## Accepting a change

Look at the difference before you accept it. Many changes to a token or a primitive move the
catalog's picture, so accept that one without asking when the user directed the change, it
explains every differing pixel, and the new picture is right. The difference shows only where
the two pictures part, never whether the new one is drawn well, so enlarge the changed part of
`tests/visual/differences/catalog.capture.png` and check its spacing and alignment there:

```bash
mise exec -- just catalog-accept "what the catalog now shows"
```

It rewrites `catalog.png` alone. Accept any other baseline only at the user's explicit
direction:

```bash
mise exec -- just visual-accept "why the new rendering is intended"
```

It rewrites every baseline that differs by more than the tolerance and writes each missing one.
Both refuse without a reason. With one, they append the date, the reason and the changed files
to [visual-baseline-changelog.md](visual-baseline-changelog.md). A capture within the
tolerance leaves its baseline as it was. Review the change as an image diff before committing
it (GitHub's rich diff for PNGs, or `git difftool` with an image viewer). Never set
`TRUNK_ACCEPT_VISUAL_BASELINES` by hand: it skips the changelog.

A new repository in `graph-lanes`, `graph-merges` or `stash-lanes` fails the suite twice until
it is accepted. The coverage test fails because the list in `graph.test.ts` does not name it,
and once it is named, its capture has no baseline. `kitchen-sink` is one repository, found as
its case's directory, so a repository added to that case outside that directory is neither
captured nor flagged. Removing a repository leaves its baseline behind with nothing to flag
it, so delete the PNG in the same change.

## Wall time

The suite takes about 25 s on an M5 Pro with its builds warm. Five pages are the default
because five is the most tests vitest runs at once without a change to its configuration, and
six or eight, with that raised to match, were no faster.

Alternatives not taken:

- One `app_host` shared by every capture. Spawning one takes about 8 ms, and a shared host
  carries the prefs one capture writes into the next.
- Caching the fixture build between runs. It takes about a second, beside the pages loading,
  and a cache would have to notice every change to the fixture crate.
- One browser context for every page, so the pages share one HTTP cache. Each page loads the
  app once, so there is only that load to save, and it measured no faster.
- Mounting `CommitGraph.svelte` alone on the committed layout exports. It bypasses the real app
  and its commands, so it is not the end-to-end render the pictures are for.

## What it does not cover

- The system's WebKit. Playwright ships its own WebKit build, not
  the WKWebView Trunk renders in on macOS. A macOS update that changes only the system
  WebKit passes this suite. Playwright's build still draws through the system's CoreGraphics,
  CoreText and QuartzCore, so a macOS update can move the captures that way, and a Playwright
  bump changes the engine the baselines pin. Treat a suite-wide failure after either as that:
  look at the images, and accept with the reason.
- Text. The graph capture holds no label: the column header and the ref pills are outside it,
  and GitHub's `macos-latest` runner draws text up to 36 levels away from this Mac. The
  catalog capture masks its text and the footer captures draw theirs transparent for the same
  reason, so a type step that changes only its glyphs passes.
- Ref pills, which sit in the Branch/Tag column. The line joining each pill to
  its dot is captured where it crosses into the graph column.
- A graph pan other than the one captured, `09-column-saturation` at 56 px panned 20 px. A
  break that shows only at another offset, or in another repository, passes.
- The look of any other view. Measurements hold the layout of the diff, the tab strip, the merge
  editor and the review threads, and no picture is kept of them.
- A page zoom other than 1. Playwright cannot set a page's zoom the way the webview's own
  zoom does, and CSS `zoom` on the root is no stand-in: WebKit then reports every box in
  zoomed pixels, so the row height the graph measures grows with the zoom and the whole
  overlay is laid out at the wrong scale, which the app never does. The drive
  route (`docs/build-environment.md`) zooms the real webview with `key Meta+=`. HTML inside
  the graph's svg, which a page zoom paints in a layer of its own, is guarded in
  `src/markup-classes.test.ts` instead. CSS `zoom` does stand in for a field that compares its
  own box with its own text, as `tests/visual/writing-boxes.test.ts` measures, since WebKit
  sizes a field through the same factor under both.

Every capture holds all of its repository's rows. A repository whose commit list would scroll
in the 1800 px window fails its capture and says to raise the window's height, rather than
leaving its last rows uncompared.
