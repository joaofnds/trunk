# Measured slow patterns

Patterns that measurement showed to be slow, in the checks and in the running app, each with
the rule it earned. Review new code against them, and bring a measurement when one seems worth
violating. `docs/application-harness.md` §Budget holds what the application suite costs and
where its time goes.

## Module startup in the macOS WebView (2026-10-12)

On an M5 Pro, the native WebView received the initial assets within about 3ms of
the HTML, but often waited 80–160ms before evaluating its module entry. A tiny
module reproduced the wait; reducing the bundle or inlining its entry did not
remove it. The exact WebKit scheduling mechanism was not established.

The macOS bundle uses one classic IIFE script after the mount element and one
stylesheet. Eight serial launches of one release binary, alternating the original
module page and this build with five saved tabs, recorded median first contentful
paint at 283ms and 195ms from process launch. All eight traces reported hidden page
visibility; a gain for a visible launch has not been verified. Active graph
readiness stayed around 369ms in both. Fetching was disabled and review thread
reads were stubbed in both pages, so these are bootstrap measurements, not a
complete workload benchmark.

The tradeoff is initial JavaScript growing from 359KB to 631KB and CSS from 63KB
to 100KB, uncompressed. Views still mount on demand, and inactive repositories
still open after the active view is ready. Tauri supplies `TAURI_ENV_PLATFORM` to
its build hook; only `darwin` selects this format. Other targets and development
keep the module build. The entry URL is captured while the classic script runs,
because deferred view callbacks run after `document.currentScript` has cleared.

**Review check:** compare native first paint and graph readiness when changing
startup packaging, alongside byte counts. `scripts/production-startup.test.ts`
builds and executes a small app to check mount order, stylesheet loading, a single
startup, and opening a deferred view. Headless DOM execution cannot measure the
native WebView's module scheduling.

## Barrel imports of large libraries

`import { GitBranch } from "@lucide/svelte"` loads the barrel, and the barrel re-exports
every icon — about 3,700 modules — into every vitest worker and every dev-server start.
Seventeen files doing this cost `just app-test` 3.5 s of wall (9.41 s → 5.90 s when
removed).

**Rule:** import icons, and any member of a large collection package, by deep path:
`@lucide/svelte/icons/git-branch`. Before adopting a new dependency's barrel, look at how
many modules it re-exports.

**Review check:** `grep -rn 'from "@lucide/svelte"' src/` must return nothing — deep paths
only. For a new large package, the same question at review time.

## Scenario files that accumulate serial tests

Tests inside one file run serially, and files run in parallel across cores. So a file that
collects scenarios decides the suite's wall time once it outlasts everything else, and until
then the suite's total work decides it. Each file also starts the application's module graph
again, so a split has a cost of its own (`docs/application-harness.md` §Budget).

**Rule:** one workflow per file in `tests/app/`. Split a file when it holds more than one, and
for speed only when it is the last one running.

**Review check:** the per-file durations in the vitest output, against the suite's wall time.

## Deciding from a priced model instead of a measurement

A model of what the suite costs goes out of date as the suite grows. While it was small, each
file had a core to itself and the slowest file decided the wall time. At 131 files the total
work decides it, and splitting the slowest file moved the median by less than the spread
between runs. A model believed past that point leads to the wrong work. `isolate: false` looks
like an obvious win too, and measured slower, 12.5 s against 9.4 s.

**Rule:** before acting on the budget — and before rejecting an optimization as not worth
it — measure the actual term with `hyperfine` (serial runs, note the load average). Record
negative results in `docs/application-harness.md` §Budget so the next session doesn't
re-try them.

## Wall-clock waits inside scenarios

A wait sized to outlast a delay in the app costs that window on every call, and nothing ties
the two numbers together, so raising the delay makes every caller assert early. The app harness
freezes the scheduler and the tests advance it themselves (`docs/application-harness.md`
§Writing a scenario), so scheduled refresh work costs a flush instead of a window.

**Rule:** wait on observable state, never on a duration. Where the state comes from a
scheduled delay, advance the scheduler rather than sizing a window against it. (The testing skill's
sleep-based-waits ban is the general form; this is its cost in this suite.)

## Freshly linked binaries pay a first-exec scan (2026-08-31)

macOS scans every new executable on its first exec. Measured on this machine: a fresh
test binary (2.4 MB) took 1.03 s on first exec at 0% CPU and 5 ms on the second; a fresh
trivial C binary took 271 ms, then 2 ms. `cargo test` after one `src/lib.rs` edit relinked
all 28 test binaries the crate had then, so the run phase went 58.3 s on the first pass and 16.9 s on the
second — about 41 s of scan per relink, and it comes back after every Rust edit.
The fix is verified: the Privacy & Security → Developer Tools exemption removes the scan
entirely (fresh-binary first exec 277 ms → 2 ms; post-edit `just check` 91.3 s at load ~7
→ 62.1 s at load ~4). Three things it needed, each measured failing without: the exempted
entry must be the *responsible process* — Claude.app's helper disclaims responsibility
for the Claude Code runtime, so the toggle on Claude.app alone covered nothing and the
nested bundle (`~/Library/Application Support/Claude/claude-code/<version>/claude.app`)
had to be added itself; the host process had to be restarted after toggling; and the
bundle path carries the version number, so a Claude Code update will silently bring the
scan back until the new bundle is re-added — if the gate suddenly gains ~30 s after an
update, check this list first.

**Rule:** when timing anything that runs freshly built binaries, run it twice and report
both numbers — the first-run number is the scan, not the workload. Don't split test
binaries further without pricing the extra ~1 s+ scan each new binary adds to every
post-edit gate run.

## Rust-gate levers measured and refuted (2026-08-31)

Recorded so they aren't re-tried:

- **`[profile.dev] debug = "line-tables-only"`**: no change. Incremental post-edit build
  10.3 s vs 10.0 s at debug=2; test binaries within 2 MB of their debug=2 sizes (61→59 MB,
  23→23 MB). macOS keeps debug info in object files behind a debug map instead of linking
  it into the binary, so debug level barely touches link output or link time. Costs a full
  rebuild (~105 s) each way to try.
- **Splitting `placement.rs` into its own crate** (2026-08-07 lead): refuted by
  decomposition, not tried. The post-edit build is 33 parallel units at 2.5–4.8 s each
  behind a 3.7 s `trunk_lib` compile, 10 s wall total; a leaf-crate edit still rebuilds
  `trunk_lib` and still relinks every test binary, so the split moves ~2 s inside a 10 s
  parallel phase and leaves the dominant relink-and-scan cost intact.
- **`cargo nextest`** (adopted): runs test binaries in parallel where
  `cargo test` runs them serially — warm `just cargo-test` went 17 s → 9.5 s (7.2 s
  nextest + 1.6 s `cargo test --doc`, six consecutive clean runs), post-edit `just check`
  62 s → 49 s. The 8-minute hang of
  `store_events_survive_a_commit_racing_the_subscribe` seen on the first try did not
  reproduce on a clean tree (six runs); it coincided with another session's in-flight
  reviewdb race fix. nextest cannot run doctests, so the recipe ran `cargo test --doc`
  after it; the union was verified name-by-name against `cargo test -- --list`, which
  differs only by the one doctest.
- **Dropping `cargo test --doc`** (adopted): that second invocation cost 30s
  of compile in CI and ran nothing. `--doc` needed the `staticlib` and `cdylib` crate
  types the package declared then, which nextest never builds, so it relinked the crate
  from scratch; the tree's only fenced doc block is an ```ignore example, which no runner
  executes. With the lib rlib-only, `cargo test --doc` after nextest compiles nothing
  and its rustdoc pass takes 8s (measured 2026-09-23), still for no test. The omission
  is guarded by `doctest_guard.rs`, which scans both crates' sources in 17ms and
  fails with the file and line the moment a runnable example appears.
  The general shape: a step that exists for a case the codebase does not yet have is
  worth replacing with a check that the case has not arrived.
- **Two-lane `just check`** (measured, not adopted): running the Rust chain
  (clippy → clippy-shipped → cargo-test → app-test) concurrently with the frontend chain
  measured 41.6 s post-edit against 49.4 s serial — about 8 s, for a wrapper script,
  buffered logs, and failure reporting the serial gate gets for free.

## Every test program links the whole app again (2026-12-23)

The app had 36 programs under `src-tauri/tests/`, 29 of them compiling a copy of
`tests/common` each. Joining 34 of them into `tests/suite` took the build after an edit from
the first column to the second, on an M5 Pro with `cargo test --workspace --no-run`:

| Edited | 36 programs | 3 programs |
|---|---|---|
| `src/lib.rs` | 9.0 s, 84 s of processor time | 5.1 s, 20 s of processor time |
| a file in `tests/common` | 4.8 s | 2.2 s |
| one test | 0.9 s | 1.8 s |

The last row is the cost, since an edit to one test now compiles every test beside it.
nextest gives each test a process of its own, so what isolates them did not change.

**Rule:** a new subject is a module of `tests/suite`, never a file directly under `tests/`.

## `Diff::foreach` costs the whole diff, whatever the callbacks return (2026-09-01)

Reading one file out of a commit's diff must not go through `Diff::foreach`.
libgit2 generates each delta's patch text before it calls any callback, so a
callback that returns early on unwanted files still pays for them in full.

Measured in release on a synthetic commit, asking for one file:

| Files in the commit | `foreach`, do-nothing callbacks | build + `find_similar` + one `Patch::from_diff` |
|---|---|---|
| 50 | 5.2 ms | 0.27 ms |
| 300 | 33.3 ms | 0.49 ms |
| 1000 | 110.0 ms | 0.73 ms |

The `foreach` column is linear in the commit's total changed content, not in the
requested file's. Filtering inside the callbacks was tried and changed nothing,
which is the measurement that identified the cause.

This became live when rename detection removed the `DiffOptions::pathspec` that
used to narrow single-file diffs — a pathspec strips a rename's other side
before it can be paired, so the narrowing had to go. `diff_one_file`
in `file_diff/delta.rs` selects the delta before `entry_before_highlighting` reads it with
`Patch::from_diff`. End to end, one
file out of a 1000-file commit went from 118 ms to 4.5 ms, and stopped scaling
with the commit's width.

## `find_similar` compares every deleted file with every added one (2026-12-22)

libgit2 compares contents for each pair even where the file only moved, so pairing grew
with the square of the files moved. `paired_diff` splits such a change instead. Best of
five in a release build on an M5 Pro, on files of forty lines, before and after:

| Change | One `find_similar` | In parts |
|---|---|---|
| Commit moving 1,000 files | 314 ms | 4.7 ms |
| Commit moving 1,000 files, each edited | 325 ms | 91 ms |
| Commit moving 3,000 files | 892 ms, 2,000 of them unpaired | 15 ms |
| Commit moving 10,000 files | 2.6 s | 66 ms |
| Status with 1,000 moves staged | 316 ms | 7.1 ms |
| Status with 3,000 moves staged | 828 ms, 2,000 of them unpaired | 22 ms |
| Commit replacing 1,000 files with 1,000 unlike ones | 317 ms | 329 ms |

The last row is the comparison git makes too, up to `diff.renameLimit` files a side. The
edited row is spent reading the 2,000 versions.

## A custom property changed on the commit list's root costs 11 to 12ms (2026-09-24)

A custom property changed on the commit list's root cost 11 to 12ms whether or not a
rule reads it, and so did an edit to one stylesheet rule the summaries match. That the
cost is a restyle of every element under the root is the reading the numbers below
support; WebKit's own profile was not taken. The Message pan was first built as one
custom property there that every summary's `text-indent` read.

Measured in headless WebKit (Playwright's build of WebKit 26.6) on an M5 Pro, a
production build at a 900px window, 48 rows mounted, 994 elements under the root, each
step forced to style and layout, the mean of 200 steps in each probe:

| One step writes | Cost |
|---|---|
| a custom property on the root that the summaries read | 11.8 ms |
| a custom property on the root that nothing reads | 11.7 ms |
| one stylesheet rule the summaries match | 11.1 ms |
| `text-indent` on each of the 48 summaries | 2.7 to 3.3 ms |
| the same, on summaries flattened to one text node each | 1.2 ms |
| a negative `margin-left` on an inline box inside each summary | 0.89 ms |

The indent row spans four probes of the same write: 2.7 to 3.0ms on the summaries as the
app renders them, and 3.3ms on the page that also measured the margin, where each
summary had the extra inline box around its text. Against that like-for-like 3.3ms the
margin costs about a quarter. The flattened row is what shows `text-indent` paying for
the spans inside each summary, which inherit it; the margin is on one box that passes
nothing on. Containment on the summaries (`contain: layout`, `layout size`, `strict`,
`inline-size layout`) left the indent at 2.65 to 2.83ms against 2.69 without it, one run
each. A first run of the same probes, whose output was printed and not kept, gave every
row within 7% of these. A whole Message pan step, the wheel handler's measures and the
thumb included, cost 13.0 to 13.3ms in the first build and 1.1 to 1.3ms with the
margins, over three runs each, and the margins draw the same pixels as the indent at
every offset compared, on summaries with a conventional-commit prefix and without one; a
stash's italic summary was not compared.

**Rule:** a value that changes on every frame of a scroll or a pan goes on the elements
that use it, as a property they do not pass on to their children, never on an element
every row sits under. A drag is the case this has not measured: the column widths live
on the same root, and a divider drag rewrites them on every pointer move.

**Review check:** for anything written on every frame of a scroll or a pan, ask which
element it lands on and how many elements sit under it; for a drag, measure first. The
component test "writes to nothing but the summaries' text as it pans" in
`CommitGraph.message-panning.test.ts` pins it for the Message pan: any attribute a pan writes under the
list, other than on a summary's text box, fails it. To measure frames in the running
app, `docs/performance-instrumentation.md` has `just perf`.

## Rows the backend sent, held in deep `$state`, tax every walk over them (2026-11-18)

A list of rows that arrive complete and are only ever replaced must be held in
`$state.raw`, never `$state`. Deep state wraps each row, and each object inside it, in a
proxy as it is read, and every property read then goes through a trap. The commit list
held its rows that way, and each page appended while scrolling re-ran the lane, path and
pill passes over every loaded row through those proxies.

Measured in the drive app (a production frontend over a debug Rust build) on an M5 Pro,
scrolling a 30,000-commit history steadily from row 12,200 to 14,800, the totals of the
probes around each pass divided by the pages appended:

| Per appended page | Deep `$state` | `$state.raw` |
|---|---|---|
| Main-thread work for the page | 32 ms | 6 ms |
| of it, `buildGraphData` | 17.5 ms | 1.4 ms |
| The frame the page lands in | 44 to 57 ms | 21 to 24 ms |

Under deep state the work grew with the rows loaded, from 6 ms a page at 2,800 rows to
32 ms at 14,000, so the hitch at each page got worse the further the user scrolled. Held
raw it stays flat.

**Rule:** data that arrives whole and is replaced rather than edited (rows, pages, a
response) goes in `$state.raw`, and a change assigns a new array. Keep deep `$state` for
state the component edits in place.

**Review check:** for a `$state` holding backend data, ask whether anything mutates it in
place. If nothing does, it is raw. The component test "are the rows the backend
sent, not copies of them" in `CommitGraph.paging.test.ts` pins the commit list.

## Where a warm `just check` spends its time, and levers refuted (2026-12-09)

Measured on an M5 Pro with 18 cores, the tree built, each recipe timed in `check`'s
order. Other sessions were running at the same time, and load climbed from 3 to 19 during the run:

| Recipe | Wall |
|---|---|
| cargo-test | 21 s warm, 37 s when another session's build had left 57 crates to recompile |
| visual | 22 s |
| vitest | 17 s |
| app-test | 16 s |
| clippy, then clippy-shipped | 11 s, then 4 s |
| biome, svelte-check, fmt | 7 s, 3 s, 1 s |
| the parity, contrast, sweep and hygiene recipes | under 1 s together |

The check took 121 s in all. Refuted, so these aren't tried again:

- **The first-exec scan is back.** Not so: a freshly built binary ran in 8 ms on both its
  first and second run, so the Developer Tools exemption above still holds.
- **cargo-test is held up by a few slow tests.** Not so: the tests sum to 324 s, which is
  18 s over 18 cores, and the slowest single test takes 7 s. The recipe is
  throughput-bound, so only many tests each getting faster moves it.
- **The recipes rebuild one another's dependencies.** Not so: after clippy,
  clippy-shipped, the target sweep, or visual's build, a test build compiled nothing.
- **The visual suite's setup is slow because it builds its fixture repositories.** Not so: the
  four graph cases, 4,900 files, build in 0.9 to 1.0 s at load 9, so caching them buys
  under a second. 91% of the suite is its captures.
- **Run the DOM-free unit tests under node instead of jsdom.** 81 of the 257 files pass
  under node with no setup file: 1.2 s alone against 2.8 to 3.3 s under jsdom. Inside
  the full suite, which runs files in parallel, that is at most a few seconds of 17 s,
  and it would split the config into two projects and keep a list of files. Not adopted.

## Loading jsdom for every test file took a third of the frontend suite (2026-12-23)

Vitest's default pool starts a process and loads jsdom for each of the 523 test files.
Its `vmForks` pool gives each file a global scope of its own inside processes it keeps, so
jsdom is loaded once per process and each file only makes its own window. Timed on an M5 Pro with 18
cores, the peak being the memory of every process of the run:

| Pool | Wall | Peak memory |
|---|---|---|
| `forks`, 17 workers | 30 to 39 s | 5.2 to 5.8 GB |
| `threads`, 17 workers | 26 to 34 s | 4.5 to 4.9 GB |
| `vmForks`, 17 workers | 14 to 20 s | 8.6 to 12.4 GB |
| `vmForks`, 8 workers replaced past 600 MB | 17 to 19 s | 5.5 to 5.9 GB |

The last is what `vite.config.ts` sets. On four workers with coverage, as on CI, the suite
went from 82 to 53 s. The processes grow because Node keeps a module for as long as its
process lives, which is why each is replaced past a size. Vitest calls the pool unstable
for the same reason and because an object made by a Node module fails `instanceof` against
the test's own globals (<https://vitest.dev/config/pool>). A test that needs Node's globals
belongs in `scripts/`, which runs on `forks` with no jsdom. The application suite stays on
`threads`, since 424 of its 473 tests fail on `vmThreads`.

## One Biome rule took 98% of the linter's time (2026-12-22)

`biome ci .` took 20 s and 117 s of CPU time on an M5 Pro with Biome 2.6.8, and every
check runs it. Each rule group was timed alone, then the slow group's one rule against
all the others:

| Run | Wall |
|---|---|
| Every rule | 20 s |
| `nursery/noUndeclaredCustomProperties` alone | 19.7 s |
| Every rule but that one | 0.3 s |

`src/properties.css.test.ts` now asks the same question, whether a stylesheet declares
each `var(--name)`, by reading every stylesheet and component once, in 6 ms.

**Rule:** after a linter upgrade or a new rule, time `biome ci .`. A run over a second
means one rule costs more than the rest together, so find it and ask what it is worth.
