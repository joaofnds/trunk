# Commit Graph Architecture

Deep reference for the commit graph system. Written from direct code reading and
debugging experience. Read before changing lane assignment, edge emission, or node
rendering.

---

The binding constraints on this pipeline live in `.claude/rules/commit-graph.md`. This
document explains how the algorithm works, and it paraphrases some of those constraints to
do so — the marker shapes, the `can_inline` clauses, the accepted dirtiness churn. Where the
two disagree the rule file wins, and a passage here is never a "stale doc" to bring in line
with code that broke a rule.

## Overview: The Pipeline

```
git repo
  │
  ▼
[Rust: graph.rs] snapshot()
  │    = capture() |> optional apply_visibility() |> clean/dirty lane placements, each laid out once
  │  capture() reads the repository into plain data; apply_visibility() drops the
  │  refs the user hid and every commit only they reached; placement.rs::assign_lanes()
  │  assigns columns, colors, edge types and dashed flags; graph_input.rs hydrates.
  │  Output: GraphCommit[] + max_columns
  │
  ▼
[TypeScript: wip-row.ts] withWipRow()
  │  Prepends the WIP row at index 0 while the worktree is dirty.
  │
  ▼
[TypeScript: active-lanes.ts] buildGraphData()
  │  Translates GraphCommit[] → OverlayNode[] + OverlayConnection[],
  │  one connection per parent. A parent beyond the loaded page continues
  │  the lane to the last loaded row. No lane state, no coalescing.
  │
  ▼
[TypeScript: overlay-paths.ts] buildOverlayPaths()
  │  Converts each OverlayConnection → one SVG path string
  │  (M…V vertical, or a cubic bezier 90° corner for cross-column).
  │  wipMarkerPath() draws the WIP marker's ring, one arc per dash.
  │
  ▼
[TypeScript: overlay-visible.ts] getVisibleOverlayElements()
  │  Drops paths, dots and pills outside the scrolled viewport.
  │
  ▼
[Svelte: GraphOverlay.svelte]
   Renders SVG: dots, paths, pills, and the hovered row's lane name as a
   dimmed pill built through the same path.
```

`capture()` is the one stage that reads the repository; every stage after it is a pure
transformation over plain data. What you may and may not do across stage boundaries is
a binding rule, stated once in `.claude/rules/commit-graph.md`.

---

## Layer 1: Rust Backend (`graph.rs`, `placement.rs`, `graph_input.rs`)

### Entry point

```rust
pub fn snapshot(repo: &mut git2::Repository, visibility: &RefVisibility)
    -> Result<GraphSnapshot, TrunkError>
```

Returns a `GraphSnapshot`: shared captured history, its visible source, the current
worktree state and its clean and dirty `placement::Layout` plans, each laid out the first time
something asks for it. `GraphSnapshot::page`
hydrates only requested rows. `get_commit_graph` normally reads up to 200 rows from the
requested offset. A `through` request extends that range when needed to include the target
and up to 199 following rows. A target before the offset leaves the ordinary page size in
effect. A target absent from the requested revision returns `null` before hydration, so the
jump leaves loaded depth unchanged. The viewport can still request its next page.
`get_graph_prefix`, a refresh and a visibility toggle read the caller's loaded depth from
the top, with a one-page minimum. Full hydration through `GraphSnapshot::layout` is
explicit, used by fixture and capture tools.
Search reads captured facts and visible refs for the displayed revision. A cache change
before or during the search returns `graph_changed`, so the view can retry against its
new revision. Commit statistics read bounded OID
slices, and review membership hydrates only selected commits in graph order.

When visibility is empty, the visible source shares the original capture. A nonempty
visibility filters it before laying out. A new snapshot lays out only the plan for the worktree
state it observed, since on a deep history one layout costs more than a recapture from memory:
at 300,000 commits a layout took 153.0 to 172.5 ms and a recapture with the memo held 96.8 to
104.1 ms (release build, 2026-11-18, `docs/interaction-performance.md`). Once a snapshot is published, `GraphRebuild::publish` lays out the other plan in the
background (`lay_out_unobserved_worktree_state`), so the first edit after a commit usually finds
it ready.
`with_visibility` preserves the latest worktree observation and lays out its plan without
opening the repository. `with_worktree_dirty` shares the history and both plans, laying out the
one it selects only if nothing has yet, without recapture or text cloning.
Dirty stash placement and the HEAD-lane extension still follow the same placement rules.

Application producers call `state::read_graph`, which checks ref/HEAD/upstream/stash identity
before and after capture and retries up to three times. The stamp includes ordered remote
fetch mappings: libgit2 resolves upstreams through the first matching fetch refspec.
It also includes shallow-boundary and graft metadata, which can change reachable ancestors
without moving any ref.
Capture observes staged/unstaged/conflict/untracked dirtiness once at its end. An unstable
capture cannot replace the prior graph. `GraphRebuild` serializes publication per worktree,
applies the latest visibility and fences results by opening session and generation.

Worktree refreshes compare current refs with the capture's retained ref stamp, observe
dirtiness, then check refs again. Matching refs reuse history and select that state's plan;
changed refs take the checked capture path. Local watcher invalidation withdraws the fresh
publication stamp but retains the history's ref identity. An input epoch changed during a
refresh makes the result retryable rather than acknowledging stale worktree state.

Each publication of a new capture also reaches the review follow, which moves threads off commits the
new capture no longer holds onto their rewritten copies (`follow_on_publication` in
`src-tauri/src/commands/review/rewrites.rs`). Responses carry a revision and whether that
publication is still checked; stale graph pages and commit-stat requests fail with
`graph_changed`. A revision orders the graphs of one backend process and no others. When
the server of a repository on another machine is replaced, its `repo-changed` says so
(`server_replaced`, `docs/architecture/serve-wire.md`), and the view forgets the revisions
it held, `forgetRevision` in `graph-pages.svelte.ts` among them, so the next graph it reads
is adopted whatever its number. A repository view reads its first graph, the first page or the sidebar's
push of a stored hidden set, only after its `repo-changed` listener registers, and an
unchecked first graph has everything the view shows read again (`missed` in
`src/lib/repo/announced-changes.svelte.ts`), so a change the
watcher reported before the view existed still reaches it. Completed commands emit `command_completed` and a graph revision only
while that publication remains checked. Subscribers request status, counters and relevant
diffs immediately; the graph reads the published revision at its loaded depth. Without a
checked revision, it requests a checked refresh immediately. Watcher bursts retain their
200 ms frontend coalescing deadline. Ref reconciliation shares the same reuse path, so a
watcher notification following a command does not require another history walk when refs
still match. The ordering, placement and hydration stages remain the ones below.

### Commit ordering

1. The stashes come from `stash::list`, which the sidebar reads too, and a stash list that
   will not read fails the capture. A stash joins the walk only if it
   and every one of its parents read back from the object store (`Stashes` in `graph/stashes.rs`); an
   unreadable one is skipped, so a corrupt object costs that stash its row instead of
   failing the walk for the whole repo.
2. A walk from every ref under `refs/heads`, `refs/remotes` and `refs/tags` **plus every
   walkable stash OID** (`walk_tips` in `graph.rs`), ordered by `walk_order` in `graph/walk_order.rs`, which gives
   exactly the order libgit2 1.9's `TOPOLOGICAL | TIME` revwalk gives, same-second ties
   included. A commit goes out once all its children have, and the newest such commit goes
   first. So a stash sorts above its parent whatever its committer time says, and a stash
   whose first parent is another stash falls out of the same rule. There is no separate
   ordering step for stashes and no `base_oids` list. The order is a port rather than the
   revwalk so that `capture_remembering` can answer it from commits it has already read: a
   `CommitMemo` keeps the parents, committer time and facts of every commit the last walk
   returned, and the next walk reads only the commits it lacks. The memo belongs to the
   app's registry entry for the open repository (`OpenRepo` in `state/open_repos.rs`), so closing the
   repository frees it, and a capture still running then holds only its own reference to
   the last walk. `capture` and `snapshot` remember nothing, so each call is a cold capture.
   Commits never change, so the memo goes stale only when `info/grafts` or `shallow`
   changes, which rewrites parents. libgit2 reads those two files once, when a handle
   opens, so a handle opened before a change parses under the old files. `capture` therefore
   reads both files first, then opens its own handle and parses every commit through it,
   and keeps the walk only when a second read of the files matches the first. A tip whose
   object is missing fails the capture as it does cold, but a remembered ancestor whose
   object was later lost is answered from the memo. That is corruption, and the next cold
   capture, after the repository reopens, reports it. With a fresh repository handle per
   command, a rebuild otherwise re-read the whole history: 93 ms of capture at 30,000
   commits, against 8 ms with the memo, of which opening the second handle is 0.1 ms
   (release build, 2026-11-18). The differential tests in `graph/tests/walk.rs` hold the
   port to libgit2's walk over generated histories with merges, same-second and backdated
   commits, tags on trees and blobs, symbolic refs, stashes and a shallow boundary.
3. Pushing a stash makes its parents 1.. reachable — the index tree, and the untracked
   tree under `INCLUDE_UNTRACKED`. They are dropped from the collected list, or they would
   appear as rows of their own.
4. Because a stash's parent is always in the walk, a stash keeps its connector even when
   `reset --hard` has dropped that parent from every ref. Dropping the stash is what
   removes such a commit from the graph.
5. A page slice `[offset..offset+limit]` is extracted for display, but the **lane
   algorithm runs over ALL oids** for correct lane continuity. Only the `Layout.placements`
   entries for page commits are hydrated. The slice belongs to `graph_input::layout`, the
   half that sees `offset` and `limit`.

### Core state (lane algorithm)

`assign_lanes` walks the rows with a `LaneWalk`, which holds `pending_parents` and decides
where each commit goes. The other three are fields of its `Lanes` (`placement/lanes.rs`),
which draws the edges and says which columns are free.

| Variable | Type | Purpose |
|---|---|---|
| `slots` | `Vec<Option<Awaited>>` | `slots[col] = Some(Awaited { commit, dashed })` means col is tracking `commit`'s chain (waiting for that commit to be processed). `None` = lane is free. |
| `pending_parents` | `OidMap<usize>` | `pending_parents[oid] = col` means a child already reserved column `col` for `oid`. When `oid` is processed in Phase 1, it reads this to get its column. |
| `colors` | `HashMap<usize, usize>` | Maps column → color index. Set when a branch first enters a column, removed when the branch terminates. |
| `next_color` | `usize` | Monotonically incrementing color counter. Color 0 is reserved for HEAD's own first-parent chain. The HEAD lane's upward extension takes a colour of its own unless it is the tracked upstream. |

Whichever commit takes a lane sets the `dashed` flag of its `Awaited` (`placement/lanes.rs`),
`true` for a stash and `false` otherwise. There is no separate `stash_lanes` or `reserved_cols` set; `4a9f15e`
removed the last of them in favour of carrying the flag on the lane.

### HEAD lane pre-reservation

Before processing any commit:
- Walk HEAD's first-parent chain into `head_chain: HashSet<Oid>`.
- Compute the **upward extension** via `head_lane_extension`: the commits sitting directly
  above HEAD's tip on the same first-parent line, newest first.
- Push `None` onto `slots` → column 0 exists but is free.
- Set `colors[0] = 0` (HEAD's own chain is always color 0).
- Insert every head chain member **and every extension member** into `pending_parents`
  pointing at column 0.
- When the extension exists and is *not* HEAD's tracked upstream, set `colors[0]` to a
  fresh colour instead. Processing HEAD's tip flips it back to 0, so lane 0 carries the
  extension's colour above HEAD and HEAD's colour from HEAD down.

**The extension is why a branch that is only behind renders straight while the worktree is
clean.** Its members reach Phase 1 through the `pending_parents` branch and take column 0
verbatim, so Phase 4 emits `Straight` edges all the way down to HEAD's tip and no fork is
ever produced.

**Which chain wins the extension**, when more than one continues HEAD's tip:

1. The working tree, whenever it is dirty. It has no commits to place — the frontend draws it
   as the WIP row above HEAD's tip — so it wins by yielding no extension at all, and every
   real continuation forks right under a colour of its own. Without this the WIP row sits
   above an extension commit in the same lane and reads as that commit's child.
2. HEAD's tracked upstream, when its first-parent path reaches HEAD's tip. This is the only
   case that keeps HEAD's colour.
3. Otherwise the first-parent child that the walk emitted earliest, walked upward as far
   as it goes.

Stashes are excluded from **both** candidates. A stash hangs off its parent by first parent
too and is not a continuation of that branch, so letting one into the lane would steal
column 0 and bypass `can_inline` entirely. Candidate 1 filters its resolved path, candidate 2
filters its input set.

`in_head_chain` on the output is **not** widened by any of this. It remains HEAD's own
first-parent ancestry, because it anchors the WIP row (`wip-row.ts`, `withWipRow`) and the initial
scroll target (`CommitGraph.svelte`).

The rules this implements come from twelve visual verdicts recorded in
`.boris/plans/2026-08-04-head-lane-linear-continuation-spec.md` §4.

**Key implication**: `slots[0]` is `None` throughout processing of stash
commits that come before any HEAD chain commit. The column is logically occupied
(reserved via `pending_parents`) but `slots` doesn't reflect this until the
first HEAD chain commit is actually processed and sets `slots[0] = Some(...)`.

### Per-commit processing (4 phases)

#### Phase 1: Column assignment (ACTIVATE)

```
if pending_parents.contains(oid)  → use that col (HEAD chain, merge parents, etc.)
else                              → new branch/stash, scan for free col
```

**Stashes mostly share the branch-tip codepath, with one placement exception.**
`can_inline` (`placement.rs`) puts a stash *inline* — at its parent's own column,
consuming no new lane and no new colour — when all of these hold:

1. it is a stash;
2. **the worktree is clean** (`!worktree_dirty`, read once per walk via
   `trunk_git::status::worktree_dirty`);
3. **the HEAD lane has no upward extension, or the stash's first parent is the
   extension's topmost row** (`head_lane_ext.is_empty() || ext_tip == parent_oid`, where
   `ext_tip` is `head_lane_ext.first().copied()` — both `head_lane_extension` arms return
   newest first);
4. its first parent already has a column reserved;
5. that parent is outside the HEAD chain (`!head_chain.contains(&p)`), or is the HEAD tip
   (`input.head_tip == Some(p)`);
6. the parent's column is unoccupied in `slots`.

Otherwise it takes a free column and a new colour like any branch tip.

The off-chain disjunct `!head_chain.contains(&p)` looks like it would inline a stash away
from column 0, and it does not. Clauses 4 and 6 together demand a column that is reserved in `pending_parents` but
still free in `slots`. **Two** sites leave a column in that state, both at column 0:
the HEAD-chain pre-reservation and `head_lane_extension`, both inserted by `LaneWalk::new`
(`placement.rs`). Clause 3 excludes the second except at its top row — an inline may consume the
reservation the extension left for `head_lane_ext[0]`, and only that one — so every inline
still lands at column 0. When the extension is non-empty, the admitted parent is off the
head chain and is not the HEAD tip, so the off-chain disjunct is the only half of clause 5
it can satisfy: the disjunct is load-bearing, and deleting it silently reverts the ext-tip
inline. The binding form of this invariant, and what to do when a
third such site lands, is in `.claude/rules/commit-graph.md`.
A stash whose parent sits on a topic branch off the HEAD chain branches right instead,
taking its own lane and colour (probed 2026-08-03).

Clause 2 exists because the frontend draws its WIP row in the HEAD column whenever the
worktree is dirty (`graph-pages.svelte.ts`, `rows`), and an inline stash lands in that
same column — so without it the stash square sits on the WIP line. The cost is
accepted churn: because the inline path consumes neither lane nor colour and stashes are
placed before branch tips, toggling clean↔dirty can shift an unrelated branch's colour, and
its column too when that branch sorts between the stash and the stash's parent. Both shapes
are pinned in `src-tauri/git/src/graph/tests/dirtiness.rs` (`dirtiness_relayouts_unrelated_branches`,
`dirtiness_recolors_branches_below_the_stash_parent`).

#### Phase 2: Pass-through and fork-in detection

Iterate `slots`. For each `other_col != col`:
- If `slots[other_col] == Some(oid)` → **fork-in**: a child kept this lane
  alive pointing to the current commit. Emit `ForkRight`/`ForkLeft` edge from `col`
  to `other_col`. Clean up: `slots[other_col] = None`, `colors.remove(other_col)`.
- Otherwise → **pass-through**: emit `Straight` edge at `other_col` with that lane's
  color, `dashed` from that lane slot's flag.

#### Phase 3: Terminate current slot

`slots[col] = None` — the commit has been processed.

#### Phase 4: First-parent edge emission

For the first parent:
- If `pending_parents[parent_oid] == col` (same column, already reserved):
  - Emit Straight edge using `colors[col]`, `dashed` from the lane slot's flag.
  - Set `slots[col] = Some(parent_oid)`.
- If `pending_parents[parent_oid] != col` (different column):
  - Keep lane alive: `slots[col] = Some(parent_oid)`.
  - Emit Straight edge at `col` (dashed from the lane slot's flag).
  - The parent, when later processed, detects this as a fork-in and emits ForkRight.
- If parent not in `pending_parents`:
  - Claim it: `slots[col] = Some(parent_oid)`, `pending_parents[parent_oid] = col`.
    This applies to stashes too. Pushing them into the walk means a stash's parent is
    always in the walk, so there is no orphan case to special-case.

**Stash-specific**: stashes only have one logical parent (index `0`). Parents 1+ are
internal git stash bookkeeping (index tree, untracked tree) and are ignored.

### `GraphCommit` output fields

| Field | Meaning |
|---|---|
| `column` | Swimlane index (0 = leftmost) |
| `color_index` | Color for the dot and its ref pill. Always `colors[col]`. |
| `edges` | All edges visible at this commit's row (pass-throughs, fork-in/out, straight continuation) |
| `is_branch_tip` | `slots[col]` was `None` when this commit was assigned its column |
| `is_stash` | From stash OID set |
| `is_merge` | `parent_count >= 2` AND NOT stash |
| `is_head` | One of its refs has `is_head: true` |
| `parent_oids` | For stashes: only first parent (base commit). For others: all parents. |

### Edge types

| Type | Meaning |
|---|---|
| `Straight` | `from_col == to_col`: lane continues vertically |
| `ForkRight` | Lane branches right (child at `from_col`, fork target at `to_col > from_col`) |
| `ForkLeft` | Lane branches left |
| `MergeRight` | Merge from the right |
| `MergeLeft` | Merge from the left |

`dashed: true` on an edge means it belongs to a stash segment.

---

## Layer 2: TypeScript — `active-lanes.ts`

### `buildGraphData(commits): OverlayGraphData`

Transforms `GraphCommit[]` into the overlay coordinate system.

**Coordinate system**:
- `x` = swimlane (column) index
- `y` = row index (0 = top)

**WIP sentinel** (`isWipRow(commit)`): handled specially.
- Emits a node at `(commit.column, y)`.
- Finds the anchor row by scanning downward for the first `in_head_chain` commit —
  the topmost displayed commit of HEAD's first-parent chain. Unlike `is_head`
  (only set when HEAD resolves to a local branch), this exists during detached
  HEAD too (e.g. mid-rebase, where it anchors on the `onto` target).
- If no head-chain row is loaded (unborn HEAD, or pagination hasn't reached the
  chain yet), no WIP connection is emitted — no anchor, no line.
- Emits dashed straight edges from WIP down to the anchor, **split around inline
  stash rows** so the dashed line doesn't visually pass through hollow stash squares.

**Per-parent connections** (every non-WIP row):
- One `OverlayConnection` per entry in `parent_oids`, child → parent.
- A parent beyond the loaded page continues the lane in the child's own column down
  to the last loaded row, and reaches the parent once that page arrives. Dropping it
  instead rendered a branch far behind its upstream — whose parent can sit hundreds
  of rows down — as a dot with nothing leaving it. A child with no straight-through
  edge does not hold its column below itself, so it gets no lane.
- Colour selection:
  - Same column: the colour of the Straight edge in the child's own column, falling
    back to the child's `color_index`.
  - Cross-column merge: the **parent's** colour — the branch being merged in.
  - Cross-column fork: the **child's** colour — the new branch.
- `dashed` is `commit.is_stash`.

**There is no lane state and no coalescing.** Each connection spans exactly one
child→parent pair, however many rows apart they sit, and Layer 3 emits one path for
each. `commit.edges[]` is read for one purpose only: the same-column colour lookup
above, and the off-page continuation, which uses that same edge to decide the child
holds its column at all. Nothing consumes the Rust `EdgeType` variants on this side.

**`OverlayConnection`**: `childX/childY` → `parentX/parentY`, plus
`colorIndex` and `dashed`. Same column and cross-column use the same record; Layer 3
branches on the coordinates.

---

## Layer 3: TypeScript — `overlay-paths.ts`

### `buildOverlayPaths(data, rowHeight): OverlayPath[]`

Pure function. Emits exactly one `OverlayPath` per `OverlayConnection`, in order.

**Coordinate helpers** (`makePathContext(rowHeight)` and the constants beside it):
```
cx(col) = col * LANE_WIDTH + LANE_WIDTH / 2 // column center x
cy(row) = row * rowHeight + rowHeight / 2   // row center y
CORNER_RADIUS = LANE_WIDTH / 2              // bezier corner radius
KAPPA = 4(√2−1)/3                           // quarter-circle control offset
MARKER_GAP = DOT_RADIUS + DASH              // where a rail stops short of a marker
```

`stopsShortOfMarker(node)` is `isStash || isWip || (isBranchTip && isMerge)`. Such a
node pulls the path end back by `MARKER_GAP` so the stroke stops at the
marker's edge instead of crossing it. A stash square and the WIP ring are unfilled, so
every stash pulls back, a tip or not, including one with another stash on top of it. A
merge circle is filled with the background, which covers the rails, and pulls back only
at a branch tip.

### Direction of travel

`rowSign = Math.sign(parentY - childY)` is `+1` when the parent sits below the child and
`-1` when it sits above. Every vertical offset is multiplied by it — the endpoint pull-in,
the corner, and the bezier control points. The magnitudes (`CORNER_RADIUS`, `MARKER_GAP`,
`KAPPA`) never change; only their sign is derived.

Layer 1 orders a stash by the walk, so it cannot emit a parent above its child. The sign
covers the transient case: pagination, and any future ordering change. Do not delete it as
dead code without reverting that ordering too.

### Which of three shapes

Decided per connection, in this order:

1. **`childX === parentX` — vertical.** `M cx(col) startY V endY`.
2. **`childNode.isMerge` — horizontal, corner, vertical.**
   `M startX startY H hTarget C … cornerX cornerY V endY`. The corner lands in the
   parent's column, `CORNER_RADIUS` from the child's row toward the parent.
3. **Otherwise (fork) — vertical, corner, horizontal.**
   `M cornerX startY V vTarget C … hStart cornerY H endX`. The corner lands in the
   child's column, at the parent's row.

Shapes 2 and 3 both keep a tail past the curve. The choice is the child node's
`isMerge` flag, not an inspection of what else occupies the target column.

Nothing guards segment length or row order. An equal-row connection emits a degenerate
path, which is safe because a commit cannot be its own parent. A guard here was removed in
milestone 2 of the backdated-stash work: it returned an empty `d` and left the row interval
inverted, so it hid one defect behind another.

That removal puts a floor under `rowHeight`. Below **18**, two nodes that stop rails short,
one row apart, pull their ends past each other and the segment inverts. At `rowHeight 17`
that was 252 of 11200 downward cases, measured before every stash stopped rails short.
`rowHeight` is a measured float from `VirtualList`, and neither sub-pixel snapping nor
browser zoom takes it near 18; only a smaller `ROW_HEIGHT` would, and
`graph-constants.test.ts` refuses one.

Every path also carries `minRow`/`maxRow`: the two rows in ascending order, never child
then parent. `overlay-visible.ts` culls on that interval, and an inverted pair drops a
partially-visible connector instead of clipping it.

### `wipMarkerPath(cx, cy, r): string`

The WIP marker's dashed ring, drawn as one solid arc per dash rather than as a circle with
`stroke-dasharray`. A dasher places dashes by its own measure of a curve, and CI's runner
measured the ring about 1.5% short where a local Mac measured it 0.5% short, which moved
dashes a pixel and failed the visual baselines. The arcs run clockwise from the
ring's rightmost point, with each dash and each gap stretched or shrunk alike from `DASH` so a
whole number of them goes round. A ring that ends partway through a dash would otherwise leave
that dash touching the first, which reads as one dash twice as long. Each coordinate is
rounded to a thousandth of a pixel, because the render goldens hold them and the last digits
of `Math.cos` and `Math.sin` differ between JavaScript runtimes.

---

## Layer 3b: TypeScript — `lane-ref.ts`

### `laneRefForRow(commits, row): RefLabel | undefined`

The ref naming the lane a row sits in, read off the row's `lane_ref`. Drives the hover
pill. This is a field lookup, not a search: `placement.rs` records which commit opened
each lane while laying the graph out, and `graph_input::layout` resolves that commit to
a ref label.

What it is not is the nearest ref above the row. Proximity is not ownership, and the
difference is visible three ways:

- A column freed by one branch and taken by another. Scanning up crosses from one line
  of history into an unrelated one, naming a branch that does not contain the row. The
  `freed-column-reuse` rule input is this shape.
- A tag pointing inside a branch's lane. Under the old rule it captured every row below
  it, so one lane read as two different branches depending where you hovered.
- A lane whose claiming ref sits beyond the loaded page. A scan only sees loaded rows,
  so a branch far behind its upstream went unnamed. The claim is resolved over the whole
  walk, so paging does not change the answer.

Consequences of naming the lane's opener:

- A lane only a tag holds is named by that tag. Branch off, commit, tag the tip, delete
  the branch: the tag is the only thing keeping that line on the graph, and the walk
  starts from `refs/tags` alongside `refs/heads`, so this needs no rule of its own.
- A merged topic branch keeps naming itself below the merge, matching the colour already
  drawn there.
- Where the claiming commit carries several refs, `RefLabel::precedence` in `graph_layout.rs` mirrors
  `sortRefs`, so a lane's name and the pill on its tip are the same ref.
- A stash claims nothing. It names a state rather than a line of history, and a clean
  worktree inlines it at the top of the lane it hangs off, where claiming would rename
  every commit on the branch below it.
- A lane no ref points at is `null`, and the pill is simply absent. Two shapes reach this:
  the merged-in side of a merge, whose absorbed branch no longer has a ref on the tip that
  opened the lane, and the `orphan-stash` rule input, where a commit is reachable only from
  a stash. A ref further down often does contain such a commit, so a containing-ref fallback
  would have a name to offer. It was offered and declined: blanks on merged history are
  accepted, and the lane rule stays a lookup rather than a containment query
  (João, 2026-09-02).

The pill itself is built by `refPill`, as every ref's pill is, from the hovered row's
node and that ref, so it renders through the ordinary pill path and differs only in opacity.
It takes no pointer events: it names a lane, not a ref on that row.

This depends on the hovered row alone and needs no viewport state. Two earlier attempts
keyed the same idea off the scroll position — a lane-label stage, then a pill re-pinned
to the first visible row — and both were reverted (`03015f39`): they answered a question
about one row by reasoning about the whole viewport, which made them hard to place and
impossible to test in a harness where nothing scrolls.

---

## Layer 4: Svelte — `GraphOverlay.svelte`

`CommitGraph.svelte` hands the overlay its rows, and the virtual list places it over them.
The overlay runs layers 2 and 3 and draws what they leave on screen:
- **Dots** (`GraphDot.svelte`, one branch per kind): dashed hollow circle for WIP, a `<path>`
  of one arc per dash from `wipMarkerPath` (Layer 3); dashed hollow `<rect>` for a stash;
  solid-stroke hollow circle for a merge; filled circle otherwise. WIP sits at row 0 in the head-chain
  column, which is 0 in practice.
- **Paths** (`GraphLanes.svelte`): SVG `<path>` elements from `buildOverlayPaths()`, colored by
  `laneColor(colorIndex)`, dashed via `stroke-dasharray`. Where lanes run past an edge of the column,
  `graph-band.ts` holds the dots inside it and fades the rails out under them.
- **Pills** (`RefPill.svelte`): ref labels from `OverlayRefPill[]`, and over a hovered one
  its whole list of refs or the name its column cut short.

---

## Stash Specifics

### Git stash internals

A git stash creates a commit with **2–3 parents**:
1. `parent[0]` = the base commit (HEAD at stash time) ← the only one used by the graph
2. `parent[1]` = index tree state
3. `parent[2]` = untracked files (optional)

The graph intentionally ignores parents 1+ — they are internal bookkeeping, not
part of the history DAG.

### Stash rendering

The marker shape is fixed by rule (`.claude/rules/commit-graph.md`). Its **placement** takes
one of two shapes, decided by `can_inline` (see Phase 1 above). Two inputs decide it:
worktree dirtiness, and whether the HEAD lane extends upward.

Branch-right (dirty worktree, or any other `can_inline` clause failing):

```
    ┊ □        ← stash at own col, dashed hollow rect
    ┊╱         ← dashed ForkRight connection
────●──        ← parent col=0, ForkRight edge → stash col
    │
```

1. Stash gets a free column via the standard branch-tip scan and a new colour.
2. The lane's dashed flag is set to `true`, so edges at that col render dashed.
3. Stash Phase 4: `slots[stash_col] = Some((parent_oid, true))`, `pending_parents[parent_oid] = stash_col`, emit dashed Straight.
4. Parent Phase 2: detects fork-in at `stash_col`, emits dashed `ForkRight`.
5. Parent Phase 2 cleanup: `slots[stash_col] = None`, `colors.remove`.

Inline (clean worktree, no HEAD-lane extension, parent is the HEAD tip and its column is free):

```
    □          ← stash in the parent's own column, dashed hollow rect
    ┊          ← dashed Straight, no fork
────●──        ← parent, no ForkRight
    │
```

The stash takes the parent's column verbatim and inherits its colour, consuming no new
lane and no new colour. `max_columns` is unchanged.

---

## Coupling Hazards

The lane algorithm has deeply coupled state. Changing any one thing cascades:

| If you change... | ...it affects |
|---|---|
| A lane's dashed flag | Every pass-through edge at that column gets dashed |
| `pending_parents` removal timing | Fork-in detection in Phase 2 depends on `slots` holding the child's oid until the parent is processed |
| `slots` layout | `max_columns` high-water mark, `is_branch_tip` detection, fork-in scan all use this |
| The dirtiness read | Stash placement (`can_inline`) and the HEAD lane's upward extension (`head_lane_extension`), and through both the column and colour of unrelated branches — see Phase 1 |

**Where the stash-specific code is**: (1) parent filtering (only first parent), (2) the
lane's dashed flag, (3) `is_stash` flag on output, (4) the `can_inline` placement exception,
(5) the readability pre-flight that keeps an unreadable stash out of the walk. What each is *allowed* to do (the rendering
shape, the dirtiness dependency, the post-processing prohibition) is stated once, in
`.claude/rules/commit-graph.md`.

---

## Testing

Test commands are in `.claude/rules/commit-graph.md`.

`just visual` screenshots the graph column of every `graph-lanes`, `graph-merges`, `stash-lanes`
and `kitchen-sink` repository, and one narrowed column, unpanned and panned sideways, and
compares each with its committed baseline (`docs/visual-regression.md`). What it does not
capture, the ref pills among them, still takes `just dev` and a look.
The `06-stash-lanes` case of the fixture corpus (`just fixtures 06-stash-lanes`,
`docs/fixtures.md`) builds a set of repos covering
inline placement, each flavour of dirtiness, the multi-stash, orphan, detached-HEAD,
merge-tip and bare cases, and both accepted-churn shapes, with a per-scenario checklist. `scripts/qa-stash-probe.sh` dumps each
fixture's layout as one text file, so a change to Layer 1 can be diffed against a baseline.

For Layer 3, `scripts/graph-connector-render.ts` writes an SVG of the connector shapes
`buildPath()` emits — run it before and after a change and open both. It covers the upward
cases a dev build cannot reach, since Layer 1 orders stashes by the walk:

```
bun run scripts/graph-connector-render.ts > connectors.svg
```

### Golden corpus

`src-tauri/git/src/graph_input/tests/golden_corpus.rs` lays out every fixture and compares the
result against a committed golden under `src-tauri/git/graph-corpus/goldens/graph/`, plus a
JSON export under `src-tauri/git/graph-corpus/goldens/exports/` that the TypeScript render
suite consumes.

The suite builds no git repository. It reads one committed **captured input** per fixture
from `src-tauri/git/graph-corpus/inputs/`, a `FixtureInput` holding everything `graph::snapshot` reads
from a repository plus the `wipCount` the app would pass, and drives `graph_input::layout`
over it. That is what makes a mutation cycle cheap enough to run by hand: `just graph-sweep`
applies one mutation, runs the graph suites and restores, and no cycle pays for building
a git repository. `cargo mutants` is not used for this suite — see
`docs/commit-graph-mutation-ledger.md` for the measurement and why it is a dated audit rather
than a gate.

**Editing a graph case in `src-tauri/fixtures/src/cases/` therefore changes nothing until
someone runs `just graph-capture`**, which rebuilds the corpus into a throwaway directory
and rewrites every input. The same recipe then rebuilds the named-rule shapes in
`src-tauri/git/src/graph/tests/shapes/` and rewrites `src-tauri/git/graph-corpus/rule-inputs/`,
which the hand-asserted tests in `src-tauri/git/src/graph/tests/` read. The fidelity check, which runs
with the other Rust tests and alone as `just graph-fidelity`, fails when one of those rule
inputs no longer equals a fresh capture of its repository. Two consecutive runs must produce identical files; that reproducibility check
replaced the one the suite used to make on every run. `graph-capture` is upstream of the
goldens and is not `graph-accept` — a capture that moves a layout turns the suite red, and
that redness is the signal.

A red golden is a suspected defect, not a stale artifact. Accept a change only with
`just graph-accept "<reason>"`, which records the reason in `docs/commit-graph-changelog.md`.
Never set `TRUNK_ACCEPT_GRAPH_GOLDENS` by hand, and never accept a change without the
user's explicit direction; `.claude/rules/commit-graph.md` is the binding source.
A red visual baseline in `tests/visual/baselines/` is held to the same rule. Accept it only
with `just visual-accept "<reason>"`, which records the reason in
`docs/visual-baseline-changelog.md`, and never set `TRUNK_ACCEPT_VISUAL_BASELINES` by hand.

Three cases build the corpus, offline, behind `just graph-capture`: `04-graph-lanes`,
`05-graph-merges` and `06-stash-lanes` of the `trunk-fixtures` crate, which builds every
fixture Trunk is tested against (`docs/fixtures.md`); the graph suites build no fixture,
because the captured inputs are committed here. The
`05-graph-merges` case covers the merge, multi-branch, ordering and column-pressure shapes:

| Shape | Fixture |
|---|---|
| Octopus merge, three or more parents | `01-octopus-merge` |
| Criss-cross merge | `02-criss-cross` |
| A merge whose parents are themselves merges | `03-merge-of-merges` |
| Three or more topic branches contending for lanes | `04-three-topics` |
| Sequential merges of several branches into one line | `05-sequential-merges` |
| A merge whose second parent sorts above its first | `06-merge-second-parent-newer` |
| A fork whose sibling tip sorts older | `07-fork-sibling-older`, against `08-fork-sibling-newer` |
| Column saturation and freed-column reuse | `09-column-saturation` |
| A merge edge pointing left | `10-merge-parent-left` |
| A fork-out edge pointing left | `11-fork-in-left` |
| A pagination boundary cutting a fork and a merge | `12-pagination-boundary` |
| The leftward half of `find_free_column_near`'s spiral | `13-freed-column-left` |
| That spiral trying its right before its left | `14-spiral-right-before-left` |

The last four rows exist because the earlier 33-fixture corpus produced no `MergeLeft` and
no `ForkLeft` edge at all, and never took the spiral's leftward branch. Every mutation of
those code paths survived the whole suite *then*. Milestone 2's widening killed ten of them,
and the survivor closure behind `docs/commit-graph-mutation-ledger.md` closed the rest —
each one killed, or carrying a construction proof that it cannot be killed by any input.

Fixtures 13 and 14 look alike and are not interchangeable. Both free column 1 through an
orphan branch's root, then allocate against a target of column 2. In 13 column 3 is occupied,
so the search falls back leftward to column 1. In 14 nothing holds column 3, so the search
extends rightward instead. Only the pair distinguishes a rightward step from a leftward one.

Key test cases to maintain (in `src-tauri/git/src/graph/tests/` unless a bullet names another file):
- `stash_inline_on_head_tip` — clean tree, stash on the HEAD tip: parent's column, parent's colour
- `an_inline_stash_is_the_only_dashed_line_in_its_lane` — the same shape: dashed Straight, no ForkRight
- `stash_inline_with_topic_branch` — inline still holds with another branch present
- `stash_stays_inline_when_worktree_clean` / `stash_branches_right_when_worktree_dirty` — the paired control for the dirtiness clause
- `stash_branches_right_when_only_untracked` / `..._only_staged` — pins `include_untracked(true)` and the `INDEX_*` bits
- `multiple_stashes_on_same_parent` — the newest inlines, the older branches right
- `stash_branches_right_when_head_chain_occupies_lane` — asserts the branch-right shape; it does not pin the off-chain disjunct (row 11 survived it — see the ledger's AC-7 findings). The disjunct is pinned by the ext-tip inline tests in `src-tauri/git/src/placement/tests.rs` (`a_stash_on_the_upstream_extension_tip_inlines_into_the_head_lane` and its tiebreak twin — the admitted parent satisfies only the off-chain arm) alongside `a_stash_below_the_head_tip_branches_out_of_the_head_lane`, which is what first flipped row 11 to `killed`
- `a_stash_on_the_upstream_extension_tip_inlines_end_to_end` — the tracked-upstream arm's end-to-end witness: a stash parented on the extension tip inlines at column 0 through the real pipeline (`stash-on-upstream-extension-tip` rule input)
- `dirtiness_relayouts_unrelated_branches` / `dirtiness_recolors_branches_below_the_stash_parent` — the accepted churn
- `graph_and_dirty_counts_agree_when_*` — the graph and the changed files the WIP row counts never disagree about dirtiness
- `snapshot_on_bare_repo_does_not_error` — `statuses()` refuses bare repos; the walk must survive it
- `orphan_stash_shows_its_parent` — a parent dropped from every ref still gets a row, and the dashed connector lands on it
- `first_parent_never_sorts_above_its_child` / `no_oid_appears_twice` — over every stash shape whose ordering committer time could invert
- `unreadable_stash_commit_is_skipped` / `unreadable_stash_index_commit_is_skipped` — one bad object costs one stash, not the graph
- WIP + stash coexist — dashed WIP line splits around inline stash nodes

---

## File Map

| File | Role |
|---|---|
| `src-tauri/git/src/graph.rs` | `capture()` — every git2 read the pipeline makes, into the algorithm's inputs. Under `graph/`: the walk's order, the stashes that join it, the refs that label each commit, and the memo of commits already read |
| `src-tauri/git/src/placement.rs` | `assign_lanes()` — the pure lane algorithm: which column each commit takes and what it hands its parents. Under `placement/`: the HEAD lane's members, and the lanes themselves with their colours, claims and edges |
| `src-tauri/git/src/graph_input.rs` | `GraphSource`, `RefVisibility`, `apply_visibility()`, `layout()`, the committed input format the golden suite reads, and `GraphSnapshot`, shared history plus clean/dirty lane placements laid out on first use and bounded hydration; visibility changes lay out without a walk. Under `graph_input/`: each of the three, and the committed format |
| `src-tauri/git/src/layout_dump.rs` | Renders a `GraphResult` as the deterministic text the committed layout text goldens (`goldens/graph/*.txt`) are pinned against; the JSON exports and the frontend render goldens have their own renderers |
| `src-tauri/git/src/status.rs` | The one definition of worktree dirtiness, shared with the status that lists the changed files |
| `src-tauri/git/src/graph_layout.rs` | What `layout()` returns: `GraphResult`, its `GraphCommit` rows with their `GraphEdge`s, and the `RefLabel`s on them |
| `src/lib/graph/wip-row.ts` | `withWipRow()` — prepends the WIP row at index 0 while the worktree is dirty |
| `src/lib/graph/active-lanes.ts` | `buildGraphData()` — the overlay's nodes, per-parent connections, off-page lane continuation, WIP sentinel |
| `src/lib/graph/overlay-paths.ts` | `buildOverlayPaths()` — SVG path generation; `wipMarkerPath()` — the WIP marker's ring |
| `src/lib/graph/overlay-visible.ts` | Viewport culling of paths, dots and pills before render |
| `src/lib/graph/lane-ref.ts` | `laneRefForRow()` — reads a row's `lane_ref`, the ref that opened its lane, for the hover pill |
| `src/lib/refs/ref-visibility.ts` | The frontend's `RefVisibility`, mirroring the Rust value object field for field; which refs the user hid, and the predicates the sidebar reads |
| `src/lib/graph/graph-constants.ts` | The sizes the graph is drawn in: the lane width, the dot radius, the strokes and the ref pills |
| `src/lib/graph/graph-band.ts` | Where dots are held and rails fade once lanes run past an edge of the Graph column |
| `src/components/graph/CommitGraph.svelte` | Lays out the rows `src/lib/graph/graph-pages.svelte.ts` reads and holds for the repository's view, and places the overlay over them |
| `src/components/graph/GraphOverlay.svelte` | Runs layers 2 and 3 over the rows and draws what is on screen, the hovered row's lane label included |
| `src/components/graph/GraphLanes.svelte`, `src/components/graph/GraphDot.svelte` | The rails and the dot shapes |
| `src/components/graph/RefPill.svelte` | A ref pill, its badge and its connector to the dot |
| `src-tauri/git/src/graph/tests/` | Owns the named-rule layout assertions, read from `graph-corpus/rule-inputs/`, one file per subject: `merges`, `colors`, `paging`, `head_lane`, `stash_lanes`, `stash_rows`, `unreadable_stashes` and `dirtiness`; the set that still builds a repository is enumerated in `.claude/rules/commit-graph.md`, split into the tests bound to stay and the ones merely not yet migrated |
| `src-tauri/git/src/graph/tests/fidelity.rs` | Captures every named-rule shape into `graph-corpus/rule-inputs/`, and holds the fidelity check `just graph-fidelity` runs |
| `src-tauri/git/src/graph/tests/shapes/` | The one copy of each repository shape, shared by the capture and the repository tests that remain |
| `src-tauri/git/src/placement/tests.rs` | Pins `assign_lanes()` from hand-written walks: the missing-parent contract and the descent rules |
| `src-tauri/git/src/graph_input/hydration/tests.rs`, `captured/tests.rs`, `visibility/tests.rs` and `snapshot/tests.rs` beside it | Pin `layout()`'s page slice and row hydration, the committed input format, what hiding a ref drops, and the shared history's cached layouts |
| `src-tauri/git/src/graph_input/tests/golden_corpus.rs` | Drives every captured input against its committed golden and export, including the hidden-ref variant |
| `src/components/graph/CommitGraph.render.test.ts` | Pins the rendered SVG against `src/__tests__/goldens/graph-render/`: node shapes, dashed flags, connector geometry |
| `src/components/graph/CommitGraph.scrolled.test.ts` | Pins the overlay behind a viewport shorter than the fixture: the culled window, its row height, and that it moves on scroll. The render goldens all mount unscrolled and cannot see any of it |
| `src/components/graph/CommitGraph.*.test.ts` | Pin the component behaviour no golden covers, one file per thing the user does: the rows and keys (`test`, `keys`), the menus and what they run (`menu`, `operations`, `checkout`, `refs`), the columns (`columns`, `column-fit`, `column-widths`), sideways pans (`graph-panning`, `message-panning`), the search (`search`, `search-rebuild`, `search-jump`) and two graphs in one document (`side-by-side`) |
| `src/components/graph/CommitGraph.paging.test.ts`, `page-depth`, `rebuild` and `refresh` beside it | Pin which rows the list holds as pages, rebuilds, cached revisions and refreshes land in any order, and that a refresh is consumed once across pane remounts |
| `src/components/graph/CommitGraph.autofetch.test.ts` | Pins initial/revised graph reads, graph_changed recovery, retained OID statistics, and refs-only replacement at the loaded depth with selection and viewport preserved |
| `src/components/graph/CommitGraph.stats.test.ts` | Pins bounded, active-tab stats reads for the virtual list's rendered range |
| `tests/visual/graph.test.ts` | Screenshots the real app's graph column in Playwright's WebKit for every `graph-lanes`, `graph-merges`, `stash-lanes` and `kitchen-sink` repository, and one narrowed column, unpanned and panned sideways, and compares each with its committed baseline in `tests/visual/baselines/`. It is the only suite that sees paint. The render goldens compare markup, in which an erased rail and a drawn one are identical, so a green render golden is not evidence the graph draws (`docs/visual-regression.md`) |

This table and the `paths:` list in `.claude/rules/commit-graph.md` are **no longer the same
set**, and that is deliberate. This table explains the pipeline: the stages a reader follows the
data through, plus the suites that pin them. `paths:` decides which files load the rule, so it
also covers the committed artifacts, the acceptance and capture doors, the test helpers and the
capture binary, the corpus and sweep scripts, the justfile and the doc mirrors. Adding **or
removing** a pipeline stage or a graph test suite means editing both, except that a file under a
folder `paths:` lists with `**` needs no entry of its own there. Every other file that
should load the rule when opened means editing `paths:` only; do not grow this table to match it
(ruling 2026-08-12). Neither side states an entry count — the counts drift and nothing checks
them.
