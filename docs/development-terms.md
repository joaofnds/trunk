# Development terms

The words this project uses for its own machinery: what the app holds in memory, how the
frontend waits and lays out its widths, what the review store keeps, and what the tests are
built from. The terms of the field Trunk serves are
in [GLOSSARY.md](../GLOSSARY.md).

## Graphs and operations in memory

**Graph snapshot**: what `PublishedGraphs` holds for one repository: captured history, its ref visibility and the lane placements for a clean or dirty working tree. When history or visibility changes, the cache lays out the placement for the worktree state it observed before it shows the graph, and lays out the other one in the background. It then builds only the rows a page requests. An ordinary save can select the right placement without walking history again. A visibility toggle uses the cached capture without opening the repository, and visibility travels with its placements, so the cache cannot serve a graph built under a different hidden set.

**Graph cache**: the built commit graph held for each open repository. A rebuild writes a
whole entry rather than mutating one, so a reader sees either the graph as it was or the
graph as it now is, never a half-updated one. Per-worktree publication gates, opening
sessions and publication generations prevent an older capture from replacing a newer
graph or reopening a closed cache. Input epochs track local invalidations without
discarding a capture already in progress. A multi-worktree operation publishes each
worktree separately.

**Graph revision**: a monotonically increasing identity for a published graph cache
entry. Change notifications and graph responses carry it. Requests for another page,
search results or graph-indexed statistics name the displayed revision. A cache
replacement can reject an older read before its notification reaches the frontend.

**Page**: one fixed-size slice of the laid-out graph the frontend fetches at a time,
200 rows. The backend owns that size, in `commands/history/graph.rs`, and each answer
says whether more rows follow it. A page is a slice of the layout as it stands when the
request is answered, so it is only meaningful against the layout that produced it.

**Stale page**: a page that lands after the graph was rebuilt underneath it, describing a
layout that no longer exists. It is dropped rather than appended, because its rows were laid
out under the old graph while the paging offset now indexes the new one. A drop
is silent: it sets no error, and the caller sees only that the list did not grow.

**Non-progressing attempt**: a page request that returned without growing the loaded list,
whether it was rejected or dropped as stale. It is the one signature the two failure modes
share, and what a paging loop counts to know it is not getting anywhere.

**Loading edge**: the state where the virtual list's rendered range reaches within
`LOAD_AHEAD_ROWS` rows (`VirtualList.svelte`) of the end of what is loaded, which is the condition that asks
for the next page. Reaching it is the whole trigger for paging. No search, jump or
gesture is required, only scrolling until the tail is in view.

**Loaded depth**: how many commit rows the frontend has actually paged in, which
`CommitGraph.loadedRows()` reports and a rebuild is asked to preserve. Distinct from the
rendered row count, which is the virtual list's window over that depth and stays small
however deep the list goes. A test that counts DOM rows measures the window, not the depth.

**Stats cache**: the diff stat computed for each commit, per repository, filling the
graph's Diff column. A commit's diff never changes, so an entry is never invalidated,
only dropped wholesale when its repository closes. Filled lazily and only while that
column is visible.

**Open repositories**: the repositories the app currently has open, mapping the path the
frontend addresses a repository by to where it lives on disk. Commands take a snapshot of it
rather than holding the lock across their work, so a repository closed mid-command still
resolves. The window is the command's own duration. Asking it for a repository it does not
hold is the `not_open` error every command seam owes the frontend, pinned at each seam by
`tests/suite/host/repositories_not_open.rs`.

**Remote operation registry**: identity-based reservations for fetch, pull and push,
acquired before spawning a process and held through its exit and graph reconciliation.
Canonical Git common directories serialize aliases and linked worktrees. Background jobs
also require the application-wide permit. A user's fetch, pull or push waits for a background
fetch on its repository rather than failing on it. Cancellation keeps the reservation until
the executing owner joins its process and releases it.

## Time and effects in the frontend

**Scheduler**: the seam through which a component puts work off until later, as a
timer or as the next frame the page draws. Lives in `src/lib/scheduler.ts`. Components
read it from Svelte context with `getScheduler()`, which throws where nothing handed one
over, so no component runs on the page's own timers by accident. `src/mount-app.ts` hands
the app the real one, and a test hands over the fake through `clockContext`. It also reads
monotonic time through `currentTimeMs()` and the time of day through `wallTimeMs()`, so a
deadline and a displayed age stand on the same driven clock as the timers.

**Minute clock**: the minute of the day every label that says how long ago reads, from
`src/lib/minute-clock.svelte.ts`. `App.svelte` provides one for the window, which runs one
timer while any label is on screen and none otherwise.

**Owned timer**: a component's single pending callback, created during initialisation
from `src/lib/owned-timer.ts`. Arming it replaces whatever was pending, destroying the
component cancels it, and arming after destroy does nothing, so no callback can fire
against a component that is gone. It reads the scheduler from context, so the fake
scheduler drives it. A bare `setTimeout` in a component outlives it.

**Fake scheduler**: the double for the scheduler: timers and frames queue instead of firing,
and the time of day stands where the test put it.
Installed through `mount()`'s `context` option before the root mounts, the same shape as the
transport seam. `flush()` fires whatever is pending now; `elapse()` waits for a timer to be
armed and then fires it, so a test says "the debounce ran" instead of guessing a quiet
window. `elapseUntil()` fires timers while waiting on a condition, for the actions that emit
`repo-changed` more than once; `settled()` runs every refresh out before a gesture a
re-render would disturb.

**Dead effect**: a Svelte effect that returned before reading any reactive state, so the
runtime recorded no dependencies for it and nothing can ever invalidate it again. An
effect whose early-return guard reads only plain variables ends this way, and the symptom
is a feature that works until the first time its guard trips and never again.

## Widths in the commit list and the panes

[A decision record](decisions/2026-09-21-column-widths-are-measured-not-declared.md) says why
columns are measured.

**Fit**: the width a sized column computes for what it draws, in the font it draws it in,
from the rows that have loaded. Graph fits its lane count, Date
the widest label the relative clock can ever produce, SHA seven characters, so neither moves
as pages load; Branch/Tag fits the widest pill on a loaded row, badge included, and Author
the widest name. A fit keeps a running maximum across loaded pages, so scrolling into a
wider author widens the column and scrolling on never narrows it. Narrowing is correct only
when the commits themselves changed, as a visibility toggle can do by hiding the widest
author's commit. A fit is bounded by its cap and by the list: the sized columns'
fits share the list's width less the slack column's floor, and when they do not all fit
they yield toward their floors, in the order the decision record gives. A column with a user
width is exempt from fitting.

**User width**: a width the user set by dragging a column's divider. It replaces the
column's fit, has a floor and no ceiling, is stored by column id for the repository it
was set in, and holds until a double-click on the divider hands the column back to its fit.

**Slack column**: Message: the column with no user width, which takes what the sized columns
leave, down to a floor. The summaries loaded decide how much the fits try to leave it. Past
that floor the row is wider than the list and the surplus scrolls.

**Cap**: the most a fit may claim, per column: a fixed width for Branch/Tag and Author, which
gives way once the summaries have the room they need, and a share of the list for Graph. It
bounds what the app decides on its own and never a user width, because the app must not lay
out a column badly by itself while the user may make any width they ask for (João,
2026-09-22).

**Floor**: the narrowest a sized column may be, however its width is set: a fit, a drag, a
stored width, or the budget's yield. It is sized for what the cell must show, never for the
header word, which gives way to an icon when the column is too narrow for it: Graph's floor
is one lane, Branch/Tag's is HEAD's `main` pill whole, measured in the font it is drawn in
(João, 2026-09-23), SHA's and Date's are their whole text (João, 2026-11-25), and Diff's
and Author's are the width of the header icon and the avatar. The slack column has a floor
of its own.

**Budget**: the width the sized columns' fits share: the list's width less the slack
column's floor. Each fit is laid into it up to its cap. Author narrows toward its avatar
until the slack column has its fit, and when the fits together still exceed the budget they
yield toward their floors, Author first, so a layout the app chose fits the list whenever
the list is at least the floors' sum. A user width sits outside the
budget, which is how a dragged column can push the row past the list and into a scroll.

**Center floor**: the narrowest the center pane is drawn between the sidebar and the
detail pane, their dividers included, sized so the diff toolbar's compact controls fit
beside a file name. Each side pane has a floor of its own, under which it collapses. When
the window is too narrow for the side panes at the widths the user set, both give up the
same share of their width above their floors, and the widths the user set come back as
the window widens. Only once both stand at their floors does the center go under its own.

## Moving between commits, and failed pushes

**Commit switch**: the selected commit changing by any gesture: parent/child topology
chips, the detail-pane header pager, a graph row click, or a branch/ref jump.

**Diff-in-view navigation**: the mode where a commit file diff (or the empty-commit
placeholder) is open in the center pane and every commit switch keeps a diff in view:
the same file when the new commit touches that exact path, else the first file in the
new commit's file list. Ends when the user closes the diff or the placeholder.

**Push recovery prompt**: the persistent in-app surface Trunk shows when a push fails
with an *actionable failure*, offering quick actions that resolve the failure without
leaving the app. Ephemeral app state, scoped to one repo tab; unlike the operation
banner, it is not backed by a git repository state.

**Actionable failure**: a remote-operation failure Trunk can offer a resolving action
for: a branch that was never published, a diverged push, and a lease refusal.

**Actionless failure**: a remote-operation failure with no button that fixes it, such as a
missing SSH key, a bad credential helper, or a push a hook on the remote declined. It gets
persistent feedback and no quick actions.

## What the review store keeps

**Snapshot pin**: the keepalive ref under `refs/trunk/review-snapshots/` that holds
a snapshot against `git gc`. Without it the snapshot is collected, the comment
anchored to it drops out of the panel as `CommitGone`, and it reads stale on the CLI.

**Pin sweep**: what reclaims snapshot pins. It may only delete a pin for a
snapshot a thread has *ever* anchored to and none anchors to now. A snapshot that
never carried a thread may belong to a comment still being submitted, so it is
kept until a grace window passes. See
`docs/decisions/2026-08-31-snapshot-pin-sweep.md`.

**Content pin**: what a current-file comment is attached to: the block of text the
user selected, which occurrence of it they picked (the ordinal), and the line range
it covered when they wrote the comment. The ordinal is a display hint, not an
identity: it clamps to the last surviving occurrence, so deleting an earlier twin
moves the comment onto a different one rather than marking it stale. A different
thing from a **Snapshot pin**, which is a ref holding a commit alive; the word "pin"
carries both senses here.

**Resolved line**: the line a pinned block currently starts at. Written when the
comment is submitted, then rewritten by the same pass that recomputes the stale
marker, so it is current as of that pass rather than as of the file on disk: a repo
edited while Trunk is closed carries the line from before it until the app next
shows that repository. Absent for a thread
with no pin at all, for one whose block a pass found gone (the same condition that
raises the marker for a *pinned* thread, though a snapshot thread goes stale with no
resolved line to lose), and for a comment written before Trunk stored it at submit,
until the next pass fills it in.

## Commit graph testing

**Fixture repository**: a git repository a generator builds from scratch, with fixed
authors and spaced timestamps, so two builds produce the same history. The generator is in
version control and the repository is build output. [fixtures.md](fixtures.md) is the page
about them.

**Case**: one generator and the fixture repositories it builds for one purpose, a module of
the `trunk-fixtures` crate in `src-tauri/fixtures/`.

**Corpus fingerprint**: the text `fixtures fingerprint` prints for a set of built
repositories, everything in them that Trunk can observe, in a fixed order. Refs alone are not
enough, since a stopped merge can be lost without any ref moving. The **oracle** of a case is
its committed fingerprint, which a fresh build must match.

**Byte parity**: a verb of the fixture builder writes the same object bytes `git` writes for
the same inputs. A test builds each scenario both ways and compares the fingerprints.
`docs/decisions/2026-09-02-fixtures-built-by-libgit2.md` has the rules that make it hold.

**Fixture corpus**: the full set of fixture repositories the golden suites run over.

**Captured input**: a committed file recording everything `graph::snapshot` reads from one
fixture repository (the walk order, full unfiltered parent lists, the stash set,
`head_tip`, `tracked_upstream`, `worktree_dirty`, per-commit facts and refs), plus the
`wipCount` the app would pass alongside it. The golden suites and the named-rule tests read
these instead of building repositories, so the corpus scripts leave the test loop and only
`just graph-capture` reaches them.

Two directories, by audience. `src-tauri/git/graph-corpus/inputs/` holds one per **fixture corpus**
repository, feeding the golden suites. `src-tauri/git/graph-corpus/rule-inputs/` holds one per shape a
**named-rule test** reads, captured from `src-tauri/git/src/graph/tests/shapes/` by
`fidelity.rs` beside it. They stay apart because the golden corpus tests demand a
golden and an export for everything under `inputs/`, and a rule input has neither.

Both sit deliberately outside `src-tauri/git/graph-corpus/goldens/`: an input is a fixture change, not a
golden acceptance, and `scripts/graph-accept.sh` records every file that changes in that directory.

**Fidelity check**: `just graph-fidelity`: rebuilds every named-rule shape, re-runs
`graph::capture`, and byte-compares against the committed rule input. A migrated test never
calls `capture()`, so this is the only thing standing behind the claim that its data is what
the repository produces. It runs with the other Rust tests, and the recipe runs it alone. A
mismatch is a suspected defect, never a stale artifact.

**Layout golden**: a committed text artifact recording the complete layout `graph::snapshot`
produces for one fixture repository: every row's column, colour index, edges, flags, refs and
parent links. Rows are keyed by commit summary, not OID. The backend half of the guarantee.
"Golden" is the word the code, the recipes and the rule file use; **snapshot** names the
general technique and nothing committed.

**Layout export**: the machine-readable dump of one fixture's `graph::snapshot` output,
generated by the Rust side and committed for the TypeScript suite to consume as input. A
one-way handoff, not a cross-process test: it is what makes the frontend's conditional
guarantee ("given the backend's placement, we render it right") rest on placements the
backend actually produces.

**Render golden**: a committed serialization of the SVG the graph column emits for one
layout export: paths, dots, node shapes, and ref pills. Everything inside the `<svg>`
element. The frontend half of the guarantee.

**Named-rule test**: a hand-written, hand-asserted test whose name states a placement rule
(`upstream_outranks_a_topic_branch_for_the_head_lane`,
`stash_branches_right_when_worktree_dirty`). Distinct from a golden: a golden pins
everything and explains nothing, a named-rule test pins one rule and says what it is. Editing
one is the loud signal that intended behaviour changed.

**Ledger anchor**: the exact source text, indentation included, that one row of the
mutation ledger (`docs/commit-graph-mutation-ledger.md`) is measured at. Each row's verdict
describes the mutation of that text at that site, so the anchor is the record's key into the
code. `just graph-sweep-check` asserts every anchor matches its file exactly once and is the
only part of the sweep on the fast path. An anchor is per file, not per function: a
behaviour-preserving extraction that moves the text keeps the alarm green only while the text
and its indentation survive, and the rule file still asks for the moved rows to be re-measured.
Not a review thread's anchor, which is the lines a comment is pinned to.

**Surviving mutant**: a mutation of the placement code that the test suite fails to detect.
The operational measure of "nothing can be misplaced without a test breaking": every survivor
is a placement change no test notices.

**Row-count guard**: the assertion that a fixture's render produced one dot per row. Its
expected value is derived from the fixture, never from the render, because a truncated render is
self-consistent and an expectation stored in a golden would regenerate alongside the
truncation. Distinct from a golden in that it never regenerates.

**Silent truncation**: a render that drops rows off the tail while staying internally coherent,
deterministic and plausible. The measured failure mode of mounting the commit graph under jsdom,
where the virtual list reports a zero-height viewport and caps the render at 22 rows regardless
of fixture size. Worse than an empty render, because nothing about the artifact reveals the loss.

**Tie-break ordering / time ordering**: the two paths a fixture can take through the walk's
`TOPOLOGICAL | TIME` sort. Commits sharing a second resolve by tie-break; commits with distinct,
spaced timestamps resolve by time, and the two can yield different row orders.
`TestContext::builder` spaces commits by a day and provides `with_commit_at` for explicit
ordering cases.

## Application harness

**Application harness**: the Harness that boots the real application headlessly: the real
Svelte component tree mounted in a headless DOM, with `invoke` routed to the real
`#[tauri::command]` functions against a real git repository on disk. Exposes
`setup(options)` and `teardown()`, and hands the test an **application driver**. Distinct
from `TestContext` (`src-tauri/tests/common/context.rs`), the backend-only harness that
already exists and stops below the IPC boundary.

**Application driver**: the test's view of the application's public interface, in gestures
rather than transport: `driver.contextMenu.choose("Interactive Rebase…")`, not an
`invoke` call. Per-domain drivers aggregate under one root, mirroring
`src-tauri/tests/common/drivers/`.

**Join**: the pairing of a frontend call site with the Rust command it names: command
name, argument names, response shape, and error code. Rust declares all four, and the
frontend compiles against the types written from them, so a call site that disagrees with
its command does not build.

**Workflow**: a user-visible sequence that crosses the IPC boundary. The unit of admission
to the harness layer: one end-to-end test per workflow. Edge cases, permutations, error
branches and rule variants stay at the base of the pyramid and are never replayed wide.

**Coverage hole**: a workflow where each half is only ever asserted against a hand-written
assumption about the other. Mechanically findable from the `safeInvoke` call sites and what
asserts them.

**Harness residue**: what a headless DOM cannot observe: layout and paint,
WKWebView-specific rendering, native OS chrome, and real pointer gestures.
[application-harness.md](application-harness.md) says under What a headless DOM cannot see
which tool sees each.
