# Trunk docs

Reference material that outlives the change that produced it. Anything task-scoped —
specs, plans, review reports — stays in the gitignored `.boris/` tree instead.

## Architecture

| Doc | What it covers |
|-----|----------------|
| [architecture/updater.md](architecture/updater.md) | Update eligibility, signature trust, bounded downloads, restart admission, saved drafts, recovery, and native acceptance requirements. |
| [updater-release.md](updater-release.md) | Per-target keys, signed artifact receipts, complete feed assembly, and the release publication gate. |
| [../GLOSSARY.md](../GLOSSARY.md) | The project's domain terms in João's words: lanes and claims in the graph, the graph test corpus, dates, commit navigation, the review model, remote operations, the application harness, and time in the frontend. Read it first; add a term when you learn one. |
| [design-system.md](design-system.md) | Where every visual value comes from: the token sheet and its groups, how to add a token and what each addition owes the tests and the contrast gate, and the three Biome plugins that state which forms a color, type or length value may take, how they are tested and when one is enabled. Read before writing a stylesheet or a `<style>` block. |
| [architecture/commit-graph.md](architecture/commit-graph.md) | The graph pipeline end to end: `placement.rs` column and edge assignment, the `active-lanes.ts` overlay translation, SVG path building, and the invariants each layer owns. Read before changing lane assignment, edge emission, or node rendering; the binding rules are in `.claude/rules/commit-graph.md`. |
| [architecture/diff-highlighting.md](architecture/diff-highlighting.md) | The diff syntax-highlighting cost model: the bounded lookback windows and how faithful they are, why cost scales with the lines each hunk needs rather than with their depth or the distance between them, what that makes slower, the measured split between parsing and theme matching, the three guards that bound pathological input, and the optimisations that were measured and rejected. Read before touching `syntax.rs` or diff enrichment. |
| [architecture/diff-virtualization.md](architecture/diff-virtualization.md) | How all three diff views render through one row model and one virtual list: why code heights are computed and comment heights come from the live row, the sticky-row plus shared-`--pan-x` mechanism split view pans with, and the four ways that mechanism has been re-derived wrongly. Read before touching a diff view's geometry. |
| [architecture/scrollbars.md](architecture/scrollbars.md) | Why every native scrollbar is hidden and a themed thumb is painted from JS instead, why the thumb shows only while scrolling, the second thumb a pane gets while it scrolls sideways, the thumb a component announces for a pan it keeps itself (the Graph and Message pans), which wheel events of a swipe a pan takes and why, how dragging works, and the padding and overlay traps that make lists which fit still scroll. Read before touching `scrollbar-activity.ts`, the `::-webkit-scrollbar` rule, `VirtualList`'s height measurement, or the commit list's wheel handler. |
| [architecture/overview.md](architecture/overview.md) | Whole-system map from 2026-05-14, with automatic fetch, graph publication and remote ownership checked against source on 2026-10-11 and the pull's safety copy on 2026-10-28. Other sections retain the older snapshot. |
| [performance-patterns.md](performance-patterns.md) | Measured slow patterns and the rules they earned: barrel imports of large libraries, scenario files accumulating serial tests, deciding from priced models instead of measurements, wall-clock waits in scenarios, freshly linked binaries paying a first-exec scan, the Rust gate's levers, the macOS WebView’s module startup wait, and two other runtime costs, `Diff::foreach` walking the whole diff and a custom property on the commit list's root costing 11 to 12ms a write. Review new code against it; the suite numbers live in `application-harness.md` §Budget. |
| [fixtures.md](fixtures.md) | The fixture corpus: the `trunk-fixtures` crate that builds every repository Trunk is tested against, every case and what each proves, the fingerprint oracle each is pinned to, how to write a case, and the provenance of the two hand-built originals. Read before adding a fixture or touching a case module. |
| [architecture/serve-wire.md](architecture/serve-wire.md) | The contract between `trunk serve` and the Trunk that starts it over `ssh`: the marker and the first message, the request, reply, refusal and event lines, the raw reply an asset comes back as, the limits a viewer has to stay inside, the heartbeat and the silence limit, and the one way the server ends. Also what the viewing side in `src-tauri/src/machines/` does with it and what it does not do yet. Read before changing either. |
| [review-cli.md](review-cli.md) | The `trunk review` CLI: its eight verbs, repo and store discovery, the agent-attribution and no-leak rules, the error contract, and how live reflection reaches the running app. Read before extending the CLI or changing the review store's schema. |
| [agent-guide.md](agent-guide.md) | Setting up a coding agent to answer review comments: install with the cask, start the agent in the repository, and have it run `trunk review guide`. Read before changing the guide's procedure or the setup it needs. |

## Decisions

| Doc | Outcome |
|-----|---------|
| [decisions/2026-06-20-pierre-diffs.md](decisions/2026-06-20-pierre-diffs.md) | Rejected `@pierre/diffs`; closed the syntax-highlighting gap natively in Rust with the `two-face` syntect crate. |
| [decisions/2026-09-21-column-widths-are-measured-not-declared.md](decisions/2026-09-21-column-widths-are-measured-not-declared.md) | Why a sized column in the commit list measures what it draws rather than carrying a fixed width, why each fit stops at a cap and the fits share the list's width in a set yield order, why a user width has a floor and no ceiling, what a stored width means and why only the columns the user dragged are restored, why the pref file is treated as untrusted, when fits are measured and the budget re-applied, how the header and the rows read one width per column from a custom property on the list's root, and why, past the list's width, the table scrolls sideways under a header that mirrors it, with a swipe over the Graph column or Message panning that column to its end before it moves the table, and what a cell shows when its text does not fit: a trailing ellipsis with the whole summary or author on hover, and a ref pill cut in the middle. Read before changing column widths, their persistence, the fit effect, how a cell gets its width, how a sideways swipe pans the Graph or Message column, or how a cut cell reveals its text. |
| [decisions/2026-08-31-snapshot-pin-sweep.md](decisions/2026-08-31-snapshot-pin-sweep.md) | Why a snapshot's keepalive ref is reclaimed by a sweep instead of pruned when the snapshot is superseded, and why only a snapshot a thread has anchored to since it was last handed out may be reclaimed: a comment is submitted as two calls, so anything that judges a pin by what anchors to it right now unpins the commit an in-flight comment is about to name. Read before changing snapshot pinning, `ensure_review_snapshot`, or the sweep. |
| [decisions/2026-09-01-rename-detection-and-the-pathspec-trap.md](decisions/2026-09-01-rename-detection-and-the-pathspec-trap.md) | How a renamed file becomes one entry naming both paths: `find_similar` behind the single `detect_renames`, plus `commit_diff`/`staged_diff`. Two facts that are not visible in the code — a `DiffOptions::pathspec` excludes the delete side before any find option can pair it, so single-file diffs must build whole and select afterwards; and an unstaged workdir rename is deliberately left unpaired, because git leaves it unpaired too, which is what keeps staging clear of the TRUNK-73 divergence. Read before changing rename display, adding a `find_similar` call, or putting a pathspec back on a diff. |
| [decisions/2026-09-01-how-a-renamed-file-reads-on-one-row.md](decisions/2026-09-01-how-a-renamed-file-reads-on-one-row.md) | The Filename First and Full Path choices for changed files, and why renames in Full Path show both paths. |
| [decisions/2026-09-02-fixtures-built-by-libgit2.md](decisions/2026-09-02-fixtures-built-by-libgit2.md) | Why the fixture corpus is built by git2 inside trunk rather than by shell generators in a sibling repository, the byte rules that make git2's objects match the git binary's (message newlines, the hand-rolled stash and its reflog, git's `MERGE_MSG`, the spelled-out bare clone, the remote HEAD on first fetch), the isolation finding (libgit2 ignores `GIT_CONFIG_GLOBAL`; the search paths are blanked), the accepted differences (`AUTO_MERGE`, `ORIG_HEAD` after a reset, HEAD's reflog text), and the risk that a shape only the CLI produces can no longer appear. |
| [decisions/2026-09-02-no-pre-commit-gate.md](decisions/2026-09-02-no-pre-commit-gate.md) | Why nothing prevents a commit that fails `just check`: no git hook, no new CI job. The existing CI workflow already runs on push to `main` and its `check-parity` job keeps it mirroring the recipe list, so a second gate would be redundant; a hook running the full gate invites `--no-verify`, which hides the control rather than enforcing it. Records what this accepts — a red `main` is detected at push, not at commit — and what would reopen it. |
| [decisions/2026-09-02-redo-checks-position-and-repository.md](decisions/2026-09-02-redo-checks-position-and-repository.md) | Why redo compares HEAD's oid and the repository path instead of clearing the redo stack on named events: a missed event silently reopens the bug, and two clones of one repository share every oid, so position alone cannot tell them apart either. Both checks run in the Svelte toolbar and, authoritatively, in `redo_commit_inner` itself. Superseded in part by the 2026-11-16 record below. Read before changing undo/redo or adding another caller of `redo_commit`. |
| [decisions/2026-11-16-redo-restores-the-undone-commit.md](decisions/2026-11-16-redo-restores-the-undone-commit.md) | Why redo soft-resets the branch back to the exact commit undo took instead of committing its message again: the recommit made a new commit with today's date and whatever the index held at the click, and a hook could refuse it. Why the named commit must be a single-parent child of HEAD, and what that check leaves open. Read before changing undo/redo. |
| [decisions/2026-11-20-undo-takes-back-a-commit-or-a-branch-delete.md](decisions/2026-11-20-undo-takes-back-a-commit-or-a-branch-delete.md) | Why Undo is offered for a commit only while HEAD's reflog shows it was made by a commit since HEAD last moved any other way, so a checkout, pull or amend leaves nothing to undo; how Undo puts back a deleted branch and which comes first; how Trunk tags its own undo and redo in the reflog; what GitKraken's wider undo has that this leaves out. Read before changing undo/redo or the test builder's reflog. |
| [decisions/2026-12-02-a-repository-on-another-machine-is-served-by-trunk-beside-it.md](decisions/2026-12-02-a-repository-on-another-machine-is-served-by-trunk-beside-it.md) | How Trunk on one machine shows a repository that lives on another: the backend runs on the repository's machine as the Trunk installed there, started over the user's own ssh on Tauri's mock runtime, with what stays on the viewing machine, what the wire must do, what a round trip costs each step, and what a server is not trusted with. Holds the measurements, what was ruled out, and what nothing has measured yet. Read before building or changing anything that reaches a repository on another machine. |
| [decisions/2026-11-19-heavy-ci-jobs-do-not-wait-for-the-fast-checks.md](decisions/2026-11-19-heavy-ci-jobs-do-not-wait-for-the-fast-checks.md) | Why every CI job starts when the run starts instead of the heavy jobs waiting for the fast checks to pass: the wait sat on the critical path of every green run. What that costs: a run concludes only when its slowest job ends, even after a fast check failed, and a push starts every job at once. Why a cancel-on-failure job was not added. Read before adding `needs:` to a CI job. |
| [decisions/2026-10-03-design-system-migration-pixels.md](decisions/2026-10-03-design-system-migration-pixels.md) | What the migration onto tokens and primitives may change on screen: the system font, no pixel beyond the 1px type merges, no line-count ratchet. |
| [decisions/2026-09-05-text-on-a-word-patch-is-the-primary-color.md](decisions/2026-09-05-text-on-a-word-patch-is-the-primary-color.md) | Why a changed word sits on a strong patch (2:1 against its line) and is drawn in the primary text color rather than its syntax hue: no patch strength keeps the dim hues at AAA, and the faint patch that kept them was the defect. Numbers for the source views and the rendered markdown marks, what a changed keyword gives up, and the `just contrast` gate that holds it. Read before touching a diff tint or a word-mark token. |

## Research

| Doc | What it covers |
|-----|----------------|
| [research/large-file-diff-rendering.md](research/large-file-diff-rendering.md) | How VS Code, Zed, JetBrains, Sublime Merge, GitHub Desktop, GitHub, GitLab, Gerrit, delta and difftastic keep large-file diffs fast: thresholds, virtualization granularity, off-thread parsing and cancellation. Records which techniques depend on the diff being read-only, and which trunk tried, measured or declined. |
| [research/gitamine-graph-algorithm.md](research/gitamine-graph-algorithm.md) | The gitamine "straight branches" placement algorithm, compared against Trunk's `placement.rs`. |

## Accessibility

The theme targets WCAG AAA for text contrast. `just contrast` is the gate: it runs
`scripts/contrast/re-audit-verify.mjs`, which parses the tokens live from `src/tokens.css` and
exits 1 if any target is missed. It is part of `just check`. Add a pair there when you add a
color token.

| Doc | What it covers |
|-----|----------------|
| [accessibility/contrast-re-audit-2026-06-22.md](accessibility/contrast-re-audit-2026-06-22.md) | The 2026-06-22 pass — every surface re-derived against live source, with the fixes that landed. Its word-stack numbers describe a state the 2026-09-05 decision replaced; the gate is the current record. |
| [accessibility/contrast-audit-2026-06-22.md](accessibility/contrast-audit-2026-06-22.md) | The first pass. Superseded on the numbers, kept for its method write-up. |

## Performance

| Doc | What it covers |
|-----|----------------|
| [benchmark-gate.md](benchmark-gate.md) | The CI benchmark gate: why it benchmarks a base commit and the pushed commit in one job and compares each benchmark divided by a calibration benchmark of its workload class, which benchmark belongs to which class, how the base is chosen, how to read a failure, and how calibration generations work. Read before changing `.github/workflows/benchmarks.yml`, the `scripts/bench-*.ts` files, or any calibration benchmark. |
| [interaction-performance.md](interaction-performance.md) | Core interaction map, measured priorities, reproducible native benchmarks, accepted costs, rejected prototypes, and remaining coverage. |
| [performance-instrumentation.md](performance-instrumentation.md) | The standing measurement tooling: `just perf` and `just perf-report`, what is instrumented automatically (every Tauri command, frame gaps) and how to add a named span, why percentiles are nearest-rank, and why the gate is an env var rather than `import.meta.env.DEV`. Read before measuring anything. |
| [build-environment.md](build-environment.md) | What `just check`'s and `just dev`'s speed depends on beyond the code: the single pinned toolchain shared by every session, why switching between `just dev`, `just dev-app` and `just check` must not rebuild dependencies and how to ask cargo why one did, the oldest macOS the app runs on and the three places that declare it, the macOS Gatekeeper stall that turns minute gates into hour gates and how to diagnose it, and why no scanner may walk `src-tauri/target`. Also how an agent checks the running app: the drive route, a drive instance started and driven through shell commands with no screen tools and no grant, and where it differs from the app a user runs. Then why `just dev` is invisible to screen tools and why `just dev-app` is visible to them, which agents no longer use. Read when the gate is slow with idle CPUs, when a build rebuilds dependencies no edit touched, or before trying to drive the running app. |
| [release.md](release.md) | `just release <version>`: what it bumps (`package.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/tauri.conf.json`), its dirty-tree and non-increment guards, how it recovers from a run that committed but never tagged, and the pure/thin split between `scripts/release.ts` and the justfile recipe. Read before cutting a release or changing the recipe. |

## Known issues

[known-issues/](known-issues/) holds open bugs that are reproduced and understood but not yet
fixed, one file each. Delete the file when the fix lands. Paid-down and pending *debt* lives in
`TECH_DEBT.md` at the repo root instead — these are behavioral defects, not debt.

## History

| Doc | What it covers |
|-----|----------------|
| [history/milestones.md](history/milestones.md) | What each shipped milestone (v0.1–v0.14) delivered. |
| [history/retrospective.md](history/retrospective.md) | Lessons per milestone: what worked, what was inefficient, what to do differently. |

## Testing

| Doc | What it covers |
|-----|----------------|
| [decisions/2026-08-31-test-only-api-on-production-types.md](decisions/2026-08-31-test-only-api-on-production-types.md) | How a test waits on async production code without a wall-clock deadline: put the affordance on the production type behind a non-default `test-util` cargo feature, as tokio does for `time::pause` and Go does for `synctest.Wait`. Why `cfg(test)` cannot serve the suites in `src-tauri/tests/`, and how to verify such a gate — check the release rlib's symbols, never a dev target. Read before adding a test-only method or waiting on a duration. |
| [decisions/2026-09-02-ring-tells-a-busy-subscriber-from-a-dead-one.md](decisions/2026-09-02-ring-tells-a-busy-subscriber-from-a-dead-one.md) | Why the reviewdb doorbell sweeper decides a subscriber is dead from the pid in its socket name rather than from the `connect` error: a live listener with a full backlog and a dead one both answer `ConnectionRefused`, so unlinking on the error deafened live subscribers permanently. Read before changing `ring` or the socket naming in `reviewdb::events`. |
| [application-harness.md](application-harness.md) | `just app-test`: how a test drives the real component tree into the real command handlers against a real repository, what the host process and the transport seam do, what is deliberately faked (the watcher, the traffic lights, three Tauri surfaces) or left off (the review store poll), and the per-scenario budget. Read before adding a test under `tests/app/`. |
| [commit-graph-mutation-ledger.md](commit-graph-mutation-ledger.md) | What the commit-graph suite's mutation coverage actually is: every measured site, its verdict, and a construction proof for each survivor that cannot be killed. A dated audit, not a gate — `just graph-sweep` regenerates the table, `just graph-sweep-check` is the alarm that runs in `just check`. |
| [commit-graph-changelog.md](commit-graph-changelog.md) | Every accepted change to a commit-graph golden, with the reason it was accepted. Written only by `just graph-accept "<reason>"`; a red golden is a suspected defect, so an entry here is the record that someone decided otherwise. |
| [visual-regression.md](visual-regression.md) | `just visual`: the real app screenshotted in Playwright's WebKit against the graph fixture repositories and compared with committed baselines within 24 colour levels a channel. How to run it, read a difference image, and accept a change; the measured wall times and the alternatives tried; what it does not cover. Read before touching `tests/visual/` or when a capture differs. |
| [visual-baseline-changelog.md](visual-baseline-changelog.md) | Every accepted change to a visual baseline, with the reason. Written only by `just visual-accept "<reason>"`. |
| [decisions/2026-09-26-visual-regression-baselines.md](decisions/2026-09-26-visual-regression-baselines.md) | Why the graph column is captured per fixture repository, once at a narrowed width and once panned, and what is left uncaptured; why Playwright's WebKit on native macOS through the real app and `app_host`; why a 24-level channel tolerance (measured against GitHub's macOS runner) and not Playwright's comparator, and why vitest rather than `@playwright/test`. Marks the tolerance and the suite's place in `just check` as unsettled. |

## Retired planning tree

Trunk used GSD (`/gsd:*`) through v0.14. Its `.planning/` directory — milestone and phase
docs, quick tasks, resolved debug notes, closed todos — was retired on 2026-08-02. Everything
not carried into this folder is still in git history:

```bash
git show 5fd4683:.planning/STATE.md            # read one file
git ls-tree -r --name-only 5fd4683 .planning   # list them all
```
