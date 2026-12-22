# Trunk — Project Glossary

The project's domain terms, in the words João uses for them: one vocabulary across
conversation, code, tests, cards and docs. Read it when you start; add a term when you
learn one. A definition a card's acceptance criteria depend on is also inlined on the
card; this file is the shared reference, not hidden required context.

## Repository

**SHA**: the hash that names a commit, written as 40 hex digits. Its first few digits
name the commit too, as long as no other commit starts with them.

**Ref**: a name pointing at a commit: a local branch, a remote-tracking branch, a tag, or
a stash entry.

**HEAD**: the commit, and usually the branch, that is checked out.

**Head chain**: the commits reachable from HEAD by first parents. The WIP row sits above
the first of them.

**Working tree**: the checked-out files a person edits. A repository can have more than
one, as the Worktrees section below describes.

**Git directory**: where git keeps the repository's history and bookkeeping, `.git` in
the working tree for the main worktree. A linked worktree's is private to it, inside
the main worktree's, and shares that **common directory** with it.

**Index**: the next commit as staged so far, kept in the git directory. Git takes
`index.lock` while it writes the index, so a lock present means a checkout, a rebase or
a commit is halfway through.

**Unstaged change**: what the working tree holds that the index does not, an untracked
file among them. A file changed again after it was staged has a staged change and an
unstaged one.

**Stage**: copy a file as the working tree holds it into the index, so its unstaged
change becomes a staged one. Staging a file the working tree no longer has stages its
deletion.

**Unstage**: put a file's index entry back as HEAD holds it, so its staged change becomes
an unstaged one again. A file HEAD does not have leaves the index and stays in the
working tree, untracked.

**Conflicted file**: a file a merge, rebase or cherry-pick could not combine. The index
holds its versions apart until it is resolved, and the working tree holds it with
conflict markers around each conflict, so it is neither staged nor unstaged.

**Ignored path**: a working-tree path a `.gitignore` rule matches and the index does not
track. Changes to it change nothing git shows.

**Stash**: a saved set of uncommitted changes, kept as a commit off to the side of the
history it was taken from.

**Merge**: a commit with more than one parent.

**Fork**: the point where two lines of history part, seen from the newer side: a commit
whose parent sits in another lane.

**WIP row**: the row drawn above the head chain when the working tree has uncommitted
changes. It stands for a commit that does not exist yet.

**Editor**: the program git opens for a person to write text in, such as a commit
message. Git takes the first one set of `GIT_EDITOR`, `core.editor`, `VISUAL` and
`EDITOR`, and `vi` when none is (git-var(1)).

## Commit graph

**Lane** — a vertical swimlane in the graph column, identified by an integer column index
(0 = leftmost). One lane holds at most one chain at any given row. The terminal app draws
a lane two cells wide.

**HEAD lane** — the lane holding the checked-out commit. Trunk reserves column 0 for it.

**Lane claim** — a commit taking a free column, which happens exactly once per lane and only
at a tip. Every commit below inherits the column until the lane ends and the column is freed
for reuse.

**Lane owner** — the ref on the commit that claimed the lane. It is what the ghost pill names,
and it is not the nearest ref above: a column reused by a later branch, or a tag pointing
inside someone else's lane, are both nearer without owning anything. A lane claimed by a tag
is owned by that tag, which is how a line whose branch was deleted keeps a name.

**Rail** — the drawn line connecting a commit to its parent in the graph column. A rail
runs down a lane and curves across to another when the parent sits in a different one. The
dot marks the commit; the rail is what joins one dot to the next.

**Node**: the dot on a commit's row in its lane: filled for a commit, hollow for a merge, a
square for a stash, a dotted circle for the WIP row.

**Pill**: the label naming a commit's refs on its row, coloured by the lane of the commit it
names.

**Graph pan** — the horizontal offset that scrolls the graph column through lanes too far
right to fit in it, so no lane is unreachable when the column is narrow. Rails move with it
and fade at the column's edges; a dot whose lane has panned past an edge stays visible,
pulled in to that edge, so every commit on screen keeps its mark. Past its end in either
direction, a swipe scrolls the table instead.

**Message pan** — the horizontal offset that slides the commit summaries in the Message
column to the left, so a summary cut off at the column's edge can be read to its end
without widening the column. Every summary moves by the same offset, and the pan ends
where the longest cut summary on screen ends; past that end in either direction, as with
the Graph pan, a swipe scrolls the table.

**Linear continuation** — a commit chain connected to a given commit by unbroken first-parent
links, with no intervening fork. A branch that is strictly ahead of another on the same line
is a linear continuation of it; a diverged branch is not.

**Tracking pair** — a local branch and the remote-tracking ref named by its
`branch.<name>.merge` upstream configuration, e.g. `main` and `origin/main`. A remote-tracking
ref that is not that branch's configured upstream is not its tracking pair, however similar
the name.

**Hidden ref** — a ref the user has switched off in the sidebar. It leaves the graph the way GitKraken hides it: its pill goes, and so does every commit reachable only through hidden refs, so the remaining history is laid out and coloured as if the ref did not exist. The repository is untouched. HEAD's own branch cannot be hidden, because column 0, the WIP row and the head-lane extension assume it is in the walk (João, 2026-09-02).

**Ref visibility** — the per-repository set of hidden refs, kept in the preferences file and restored when the repository opens. Every hidden ref is named in it individually. The sidebar's section and remote toggles are bulk actions that write each row they cover, not rules of their own, so the eye on a row always shows that row's own state and a group icon can never contradict the rows beneath it. Holding group state separately was tried first and reverted: it let a row be hidden by a rule its own eye did not show, and showing a group resurrected rows the user had hidden individually (João, 2026-09-02).

**Solo** — GitKraken's inverse of hide: show only the soloed refs. Not built; a follow-up card if wanted.

**Fit** — the width a sized column computes for what it draws, in the font it draws it in,
from the rows that have loaded (earlier cards say auto-fit). Graph fits its lane count, Date
the widest label the relative clock can ever produce, SHA seven characters, so neither moves
as pages load; Branch/Tag fits the widest pill on a loaded row, badge included, and Author
the widest name. A fit keeps a running maximum across loaded pages, so scrolling into a
wider author widens the column and scrolling on never narrows it. Narrowing is correct only
when the commits themselves changed, as a visibility toggle can do by hiding the widest
author's commit (TRUNK-133). A fit is bounded by its cap and by the list: the sized columns'
fits share the list's width less the slack column's floor, and when they do not all fit
they yield toward their floors, rightmost first. A column with a user width is exempt from
fitting.

**User width** — a width the user set by dragging a column's divider. It replaces the
column's fit, has a floor and no ceiling, is stored by column id for the repository it
was set in, and holds until a double-click on the divider hands the column back to its fit.

**Slack column** — Message: the column with no fit and no user width, which takes what the
sized columns leave, down to a floor. Past that floor the row is wider than the list and the
surplus scrolls.

**Cap** — the most a fit may claim, per column: a fixed width for Branch/Tag and Author, a
share of the list for Graph. It bounds what the app decides on its own and never a user
width, because the app must not lay out a column badly by itself while the user may make
any width they ask for (João, 2026-09-22).

**Floor** — the narrowest a sized column may be, however its width is set: a fit, a drag, a
stored width, or the budget's yield. It is sized for what the cell must show, never for the
header word, which gives way to an icon when the column is too narrow for it: Graph's floor
is one lane, Branch/Tag's is HEAD's `main` pill whole, measured in the font it is drawn in
(João, 2026-09-23), SHA's and Date's are their whole text (João, 2026-11-25), and Diff's
and Author's are the width of the header icon and the avatar. The slack column has a floor
of its own.

**Budget** — the width the sized columns' fits share: the list's width less the slack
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
the window widens. Only once both stand at their floors does the center go under its own
(TRUNK-473).

**Graph snapshot**: what the commit cache holds for one repository: captured history, its ref visibility and the lane placements for a clean or dirty working tree. When history or visibility changes, the cache lays out the placement for the worktree state it observed before it shows the graph, and lays out the other one in the background. It then builds only the rows a page requests. An ordinary save can select the right placement without walking history again. A visibility toggle uses the cached capture without opening the repository, and visibility travels with its placements, so the cache cannot serve a graph built under a different hidden set (TRUNK-129, TRUNK-120, TRUNK-96).

**Page** — one fixed-size slice of the laid-out graph the frontend fetches at a time,
200 rows. Both sides hold that size independently, the backend in `history.rs` and `BATCH`
in `CommitGraph.svelte`, which reads a short response as the end of history. A page is a slice
of the layout as it stands when the request is answered, so it is only meaningful against
the layout that produced it.

**Stale page** — a page that lands after the graph was rebuilt underneath it, describing a
layout that no longer exists. It is dropped rather than appended, because its rows were laid
out under the old graph while the paging offset now indexes the new one (TRUNK-135). A drop
is silent: it sets no error, and the caller sees only that the list did not grow.

**Non-progressing attempt** — a page request that returned without growing the loaded list,
whether it was rejected or dropped as stale. It is the one signature the two failure modes
share, and what a paging loop counts to know it is not getting anywhere (TRUNK-137).

**Loading edge** — the state where the virtual list's rendered range reaches within
`loadMoreThreshold` rows of the end of what is loaded, which is the condition that asks
for the next page. Reaching it is the whole trigger for paging. No search, jump or
gesture is required, only scrolling until the tail is in view (TRUNK-147).

**Dead effect** — a Svelte effect that returned before reading any reactive state, so the
runtime recorded no dependencies for it and nothing can ever invalidate it again. An
effect whose early-return guard reads only plain variables ends this way, and the symptom
is a feature that works until the first time its guard trips and never again (TRUNK-148).

**Loaded depth** — how many commit rows the frontend has actually paged in, which
`CommitGraph.loadedRows()` reports and a rebuild is asked to preserve. Distinct from the
rendered row count, which is the virtual list's window over that depth and stays small
however deep the list goes. A test that counts DOM rows measures the window, not the depth.

## Commit graph testing

**Fixture repository** — a git repository built from scratch by a generator, with pinned
author and committer timestamps and a fixed identity so two builds produce byte-identical
history. Timestamps must be spaced, never same-second: the graph sorts with
`TOPOLOGICAL | TIME`, and same-second commits sort arbitrarily. A fixture is a program, not a
directory: the generator is what is versioned, the repository is build output. The
generators are the case modules of the `trunk-fixtures` crate in `src-tauri/fixtures/`,
built by `just fixtures` into the gitignored `repos/` (TRUNK-108 ported them from a
repository of shell and python scripts, byte for byte).

**Case** — one generator and the set of fixture repositories it builds for one purpose
(`06-stash-lanes` builds 21, `09-kitchen-sink` builds 1). Thirteen cases, 77 repositories.
Each case has a one-line summary `just fixtures-list` prints and, per built repository, a
`SCENARIO.md` saying what to look at and what would count as wrong (`06-stash-lanes` carries
one README for the corpus, `04` and `05` are described in `docs/fixtures.md`, and
`07-remote-branch` a `WALKTHROUGH.md`).

**Corpus fingerprint** — the text `fixtures fingerprint` prints for a set of built
repositories: HEAD, every ref, the stash reflog, the repository state, `MERGE_HEAD`,
`MERGE_MSG`, every unmerged index stage and the worktree status, in a fixed order. Two builds
of the same generator must print the same fingerprint, and one **oracle** fingerprint per
case lives under `src-tauri/fixtures/oracle/`, captured once from the shell corpus before the
port, which `tests/oracle.rs` compares a fresh build against. Refs alone were not enough: a
stopped merge can be lost without any ref moving (TRUNK-107). An oracle is a golden: never
edited to make a test pass.

**Byte parity** — the property that a verb of the fixture builder writes the same object bytes
`git` writes for the same inputs, so a repository built with git2 has the same OIDs as one
built with the CLI. Proven per verb by a test that builds the same scenario both ways and
compares fingerprints (`src-tauri/fixtures/tests/parity.rs`). The rules that make it hold
(message newlines, stash helper commits, reflog identity, merge labels, the spelled-out bare
clone) are in `docs/decisions/2026-09-02-fixtures-built-by-libgit2.md`.

**Fixture corpus** — the full set of fixture repositories the golden suites run over.

**Captured input** — a committed file recording everything `graph::snapshot` reads from one
fixture repository (the walk order, full unfiltered parent lists, the stash set,
`head_tip`, `tracked_upstream`, `worktree_dirty`, per-commit facts and refs), plus the
`wipCount` the app would pass alongside it. The golden suites and the named-rule tests read
these instead of building repositories, so the corpus scripts leave the test loop and only
`just graph-capture` reaches them.

Two directories, by audience. `src-tauri/tests/inputs/` holds one per **fixture corpus**
repository, feeding the golden suites. `src-tauri/tests/rule-inputs/` holds one per shape a
**named-rule test** reads, captured from `tests/common/graph_shapes.rs` by
`tests/test_graph_capture.rs`. They stay apart because `test_graph_goldens.rs` demands a
golden and an export for everything under `tests/inputs/`, and a rule input has neither.

Both sit deliberately outside `src-tauri/tests/goldens/`: an input is a fixture change, not a
golden acceptance, and `scripts/graph-accept.sh` fingerprints that directory whole.

**Fidelity check** — `just graph-fidelity`: rebuilds every named-rule shape, re-runs
`graph::capture`, and byte-compares against the committed rule input. A migrated test never
calls `capture()`, so this is the only thing standing behind the claim that its data is what
the repository produces. Offline and `#[ignore]`d, because rebuilding the repositories is the
cost the migration removed from the fast loop. A mismatch is a suspected defect, never a
stale artifact.

**Layout golden** — a committed text artifact recording the complete layout `graph::snapshot`
produces for one fixture repository: every row's column, colour index, edges, flags, refs and
parent links. Rows are keyed by commit summary, not OID. The backend half of the guarantee.
"Golden" is the word the code, the recipes and the rule file use; **snapshot** names the
general technique and nothing committed.

**Layout export** — the machine-readable dump of one fixture's `graph::snapshot` output,
generated by the Rust side and committed for the TypeScript suite to consume as input. A
one-way handoff, not a cross-process test: it is what makes the frontend's conditional
guarantee ("given the backend's placement, we render it right") rest on placements the
backend actually produces.

**Render golden** — a committed serialization of the SVG the graph column emits for one
layout export: paths, dots, node shapes, and ref pills. Everything inside the `<svg>`
element. The frontend half of the guarantee.

**Visual baseline**: a committed screenshot of part of the real app as WebKit draws it
(`tests/visual/baselines/`): the graph column over one fixture repository, the design
catalog, or a staging panel footer. Unlike a render golden it records
paint, so it sees a rail that is in the markup but not on screen. A pixel with a channel more
than 24 levels of 255 from the baseline, twice the largest difference measured between
machines, is a break until the user accepts it with a reason (`docs/visual-regression.md`).

**Named-rule test** — a hand-written, hand-asserted test whose name states a placement rule
(`upstream_outranks_a_topic_branch_for_the_head_lane`,
`stash_branches_right_when_worktree_dirty`). Distinct from a golden: a golden pins
everything and explains nothing, a named-rule test pins one rule and says what it is. Editing
one is the loud signal that intended behaviour changed.

**Ledger anchor** — the exact source text, indentation included, that one row of the
mutation ledger (`docs/commit-graph-mutation-ledger.md`) is measured at. Each row's verdict
describes the mutation of that text at that site, so the anchor is the record's key into the
code. `just graph-sweep-check` asserts every anchor matches its file exactly once and is the
only part of the sweep on the fast path. An anchor is per file, not per function: a
behaviour-preserving extraction that moves the text keeps the alarm green only while the text
and its indentation survive, and the rule file still asks for the moved rows to be re-measured.
Not a review thread's anchor, which is the lines a comment is pinned to.

**Surviving mutant** — a mutation of the placement code that the test suite fails to detect.
The operational measure of "nothing can be misplaced without a test breaking": every survivor
is a placement change no test notices.

**Row-count guard** — the assertion that a fixture's render produced one dot per row. Its
expected value is derived from the fixture, never from the render, because a truncated render is
self-consistent and an expectation stored in a golden would regenerate alongside the
truncation. Distinct from a golden in that it never regenerates.

**Silent truncation** — a render that drops rows off the tail while staying internally coherent,
deterministic and plausible. The measured failure mode of mounting the commit graph under jsdom,
where the virtual list reports a zero-height viewport and caps the render at 22 rows regardless
of fixture size. Worse than an empty render, because nothing about the artifact reveals the loss.

**Tie-break ordering / time ordering** — the two paths a fixture can take through the walk's
`TOPOLOGICAL | TIME` sort. Commits sharing a second resolve by tie-break; commits with distinct,
spaced timestamps resolve by time, and the two can yield different row orders.
`TestContext::builder` spaces commits by a day and provides `with_commit_at` for explicit
ordering cases. The shell fixture corpus is also day-spaced.

## Diff surfaces

**Content mode** — the global choice between **hunk mode**, which shows changed hunks with
context, and **full-file mode**, which shows the whole file. On request-backed Source views,
the toolbar, view and `DiffRequestOptions.showFullFile` derive from the same value in every
mounted tab; Source hunks from another mode stay hidden while their replacement loads or has
failed (TRUNK-224). Rendered Markdown holds both complete revisions and projects either mode
locally, so its rows remain available while Source reloads. A current-file view is always
full-file, as its entry below says.

**Current-file view** — the diff pane showing a tracked file's present content rather than a
diff, opened from the file finder that a review's "Comment on a file" action brings up. It is
where a current-file comment is written. It shows the file's content and never its changes,
even for a file with pending changes, so there are no hunks to choose between: it is always
full-file (TRUNK-154.3) and offers no content-mode toggle (TRUNK-201).

**Hunk**: one run of changed lines in a file's diff, with the unchanged lines around it for
context. A hunk action (staging, unstaging or discarding a hunk or some of its lines) acts on
the hunk as the view showed it. When the file has changed since and no longer holds that
hunk, the action changes nothing and the diff reloads to show the file as it is (TRUNK-458). Staging or
unstaging a hunk moves its lines alone and leaves the file's other hunks where they were.

**Old path** — where a renamed file came from, carried on every file diff as `old_path`
and null for every other status (TRUNK-82). Rename pairing runs over the whole tree
before a single file is picked out, so a rename arrives already paired from commit,
compare and staged diffs; an unstaged workdir rename is deliberately not paired, matching
git. A surface that reads a file's before side reads it by the old path, because at the
before rev the file exists only under that name: the rendered markdown view learned this
in TRUNK-162, where reading by the new path showed a moved document as all added.

**Rendered view** — the diff pane's markdown mode: both sides of a `.md` file are read at
their revs, parsed into blocks, and shown as one document with the changed blocks tinted
or word-marked, rather than as source lines. One fetch per file and rev pair; every
layout (inline/split × hunk/full) is a projection of the returned rows.

## Blame and history (2026-12-18, being built)

**Blame**: for each line of a file at one revision, the commit that last changed it,
with its author and date. A line the working tree or the index changed reads as not
committed yet. A line a stash saved reads as stashed, with the staged or unstaged layer
it was saved from, since the stash's own commits record who stashed it and when rather
than who wrote it. With ignored revisions, a line is credited to the commit before the
ignored one, and the credit marks that it passed over one. Once the reader turns on
ignoring whitespace, a line whose last change only touched whitespace is credited to the
commit before that change. Each of these choices holds per repository.

**Moved line**: a line a commit moved to another place in the same file without
changing it. Blame credits it to the commit that moved it until the reader turns on
detecting moves, which credits the commit that wrote it.

**Copied line**: a line a commit moved or copied from another file that the same commit
changed. Once the reader turns on detecting copies, blame credits the commit that wrote
the line in that file, and the credit names the file. Detecting copies detects moves too,
as git does.

**Ignore list**: a file of commits blame passes over, one SHA a line, such as the
commits that only reformatted the code. Git applies the lists `blame.ignoreRevsFile`
names in the user's configuration, and so does Trunk until the reader turns them off.
Many repositories keep one at their root as `.git-blame-ignore-revs` without
configuring it, and Trunk applies that one only once the reader turns it on. The
choice holds per repository. Where git cannot read a list, the reader can blame
without any, which turns the lists off in that repository.

**File history**: every commit that changed a file, from a revision back, newest first,
following the file through its renames. A rename is an entry of its own, and each entry
names the path the file had in that commit. Merge commits are left out, as `git log
--follow` leaves them out in the user's terminal.

**Shown file**: a file as one side of a view displays it, the version a commit holds,
the index's, the working tree's, a stash's or a review snapshot's. Blame and history
read the shown file, so one path can credit different authors on the two sides of a
diff.

**History start** (of a shown file): a commit the file's history reads back from,
with the path the file has in that commit, shown as From and its SHA. A shown file
sits on one, or on several while a merge is in progress, HEAD and each commit being
merged, and a press on its lines reads each one the lines came from. A shown file
that no commit holds yet has none. The reader can choose any file the history start
holds, changed there or not, and read that file's history from the same commit, so
its newest version can be older than the history start.

**Uncommitted change**: work no commit holds yet, standing between a shown file and its
history starts, named by where it is kept: Staged in the index, Unstaged in the working
tree, Untracked for a file Git does not track, Stashed for a stash's saved work, read as
one change, or Kept by a review for what a review's snapshot keeps. A line one wrote, or
a block one moved, is credited to the change rather than to an author, and the line's
history lists the change above the commits it came from.

**Version** (of a file): the whole file as one commit in its history left it, with that
commit's change marked and the text it replaced on the removed side. The reader steps
from a version to the next older or newer one in the file history.

**Changed files** (of a version): every file the version's commit changed, the one the
history follows among them. The reader steps to another to read it as that commit left
it, and the file history stays on its own file, so stepping back up or down the history
returns to it.

**Before this change**: from a line's credit, the file as it stood just before the
credited commit, under the path it had then, at the line that stood where the credited
line is. Pressing the credit itself opens the blame column, and pressing it with the
column open shows the version the credited commit left. Back to diff returns to the
diff the reader started from.

**Blame column**: the blame of every line a diff shows, a commit's or the staged or
unstaged changes, in a column before the line numbers. Adjacent lines one commit last
changed on the same side of the change form a run, named once at its first line and
again at the top of the view when the run starts above it. Pressing a run shows the
version its commit left. Lines no commit holds yet form runs of their own, named
Uncommitted, or Stashed in a comparison with a stash, with the staged or unstaged layer
they sit in, and open nothing. A stash shown on its own has no column. The column
credits one file, one half of it in the split layout, reads it again when the diff
reloads, and closes when the diff moves to another file.

**Line history**: every commit that changed a chosen range of lines, newest first,
following the lines as they move inside the file and through its renames, each showing
only its change to them. The reader asks for it from lines selected in a commit's diff,
read at the side of the diff they were selected on, so removed lines are read from the
commit before. A commit that only removed lines inside the range is listed, and says so.

**Character history**: what wrote each character of a chosen piece of text inside a
line, traced from the line as the view showed it, newest first. A character is credited
to the commit that wrote it, to a change no commit holds yet (Unstaged, Staged,
Untracked, Stashed, or kept by a review), or to Git's checkout where the checkout
rewrote the line. The trace follows each change to the lines the
characters stood on, across joined and split lines and renames. An edit that replaced
characters names the text that stood there before, and an edit that removed text from
between two chosen characters is listed with what it removed. Edits that changed only
the text around the selection are left out. The trace stops at a shallow clone's edge,
at a change too large to compare, committed or not, and where git's diff of a commit
does not hold the line its blame names.

**Git's checkout**: Git writing a stored file into the working tree, where the
repository's filters can give a line another text on disk than the one Git stores, as
the `ident` attribute expands `$Id$` into `$Id: <blob id> $`. Character history credits
characters only the checkout wrote to Git's checkout. A carriage return Git adds before
a line break is not one of them, since a view draws a line without it.

**Possible match**: chosen characters an edit could have kept from more than one earlier
text, or could have kept or written. Character history stops there and names each way
the characters could have come about, and the reader chooses which to follow. A choice
holds for that visit to the history, and Stop here drops it along with every choice made
after it.

## Fonts

**Interface font**: the font of everything Trunk itself says: its buttons, menus, tabs,
sidebar and commit graph. The system's own, San Francisco on a Mac, until the user
chooses another.

**Text font**: the font of what a person wrote in sentences: a commit's subject and body
where it is read or typed, a review's comments, and rendered Markdown. The interface font
until the user gives it one of its own.

**Monospace font**: the font of code and of what lines up as code does: diffs, blame,
SHAs. Until the user chooses another it is JetBrains Mono where that is installed, and
the system's own, SF Mono on a Mac, where it is not. A font is monospace when all its
characters are the same width.

## Dates (trunk-55)

**Relative date** — the compact age label (`5m ago`, `2d ago`, `just now`) produced by
`relativeLabel` in `src/lib/relative-time.ts` and shown wherever a commit timestamp is
rendered: the commit list's date column, the rebase editor, the compare panel.

**Exact date** — the full local date and time behind a relative date, GitHub-style:
medium date + long time with the GMT offset (e.g. `Aug 30, 2026, 6:07:23 PM GMT-3`),
in the user's locale and timezone. Revealed on hover via the custom `tooltip` action
and carried as the trigger's `aria-label` for accessibility.

## Commit navigation (spec 2026-08-18)

**Commit switch** — the selected commit changing by any gesture: parent/child topology
chips, the detail-pane header pager, a graph row click, or a branch/ref jump.

**Diff-in-view navigation** — the mode where a commit file diff (or the empty-commit
placeholder) is open in the center pane and every commit switch keeps a diff in view:
the same file when the new commit touches that exact path, else the first file in the
new commit's file list. Ends when the user closes the diff or the placeholder.

**Empty commit** — a commit whose file list (`list_commit_files`) has zero entries.
During diff-in-view navigation it shows a placeholder in the still-open diff pane, and
the remembered file path survives the hop.

## Reviews (persistent model, spec 2026-08-11)

**Review**: a durable, per-repo collection of threads plus a derived state. Persists
across restarts. Identified by a short id and an editable title. Multiple reviews per
repo may exist in every state.

**Review states**: derived from the review's sent threads, never stored: `open`
while a sent thread is `open` or `addressed` and its code is still there, `stale`
when every such thread carries the stale marker, `settled` when none is `open` or
`addressed`. A review with nothing sent reads `settled`, and a held thread counts
for nothing until it is sent. No close- or reopen-review gesture exists, and no
review state gates a thread action: thread states dictate actionability, so a
settled review gaining or reopening a thread is `open` again. Destructive
operations: deleting a review, a thread or a reply, in any state; the agent's watch
reports each deletion.

**Held comment**: a thread or reply the user kept back from the agent with Start a
batch, as GitHub's pending review holds one. It wears a Pending pill until the user
sends the review's batch from its header, and the whole batch reaches the agent at
once. While a review holds a batch, every new comment in it joins the batch. A
comment that is not held reaches the agent the moment it is submitted.

**Visible to the agent**: a review that is not archived and holds at least one sent
thread, and inside it only the threads and replies that are not held. The CLI
answers any other review's ids as missing. Watch reports `review_added` when a
review becomes visible, through its first sent thread or by being unarchived, and
`review_deleted` when deleting its last sent thread hides it again.

**Archived review**: a review the user put away. It is listed apart in the app,
folded under its own heading, and the agent no longer sees it: the CLI answers its
ids as missing and watch reports `review_archived`. Archiving is a stored fact,
separate from the derived state, and unarchiving brings the review back as it was.
An archived review cannot be the active one, so archiving the active review leaves
the repo with none and the next comment opens a fresh review.

**Active review** — the single review, per repo, that comment gestures land in; may
be any review that is not archived, in any state (reviews keep gaining threads; a settled one
flips back to `open`). Switching it is a one-step UI action; a gesture with no
active review auto-creates a fresh one, never silently activating an
existing review.

**Shown review**: the review the review panel shows. Until the user picks a
review in the review list or makes one with New review, it is the active review.
After that it is the review last picked or made that way, archived or not,
whichever review is made active later. The pick lasts while the repository's tab
stays open. Once the tab closes or the picked review is deleted, the pick is
forgotten and the shown review is the active one again. Showing a review never
makes it active.

**Thread** — one anchored root comment plus a flat, one-level list of replies.
The selection is the thread; replies carry no anchors and no states.

**Thread states**: `open` (default at creation, so held threads carry
states too), `addressed` (the agent's claim, settable via CLI), `done`
(user-confirmed fixed), `dismissed` (user withdrew or rejected the comment). State
lives on the thread. The CLI may only move `open → addressed`; the UI may move
`open|addressed → done|dismissed`, `addressed → open`, and `done|dismissed → open`;
nothing reaches `addressed` from the UI — it is the agent's claim by definition.
Text edits never change state. Attribution is by channel: UI = human, CLI = agent.

**Settled thread** — a thread that is `done` or `dismissed`, which waits on nobody.
One that is `open` or `addressed` still needs the user. A review is settled when
none of its sent threads needs the user.

**Unread thread**: a thread holding an agent reply the review panel has not yet
shown the user, meaning drawn in view in the panel while the app window has
focus. Not a state: an agent can answer without moving the thread, so unread is
counted apart from the state tallies (TRUNK-156).

**State change** — one move of a thread's state, kept in the thread's history: the
state it moved to, the channel that moved it, when, and for an agent's claim the
commit it named as the fix (`trunk review address --commit`). The card shows each
change between the replies it came between and sums up the latest in its header.
The history is a record for display only; the thread's own state stays the truth.

**Stale marker** — an orthogonal, derived flag on a thread whose pinned content no
longer occurs on the surface the thread targets (current-file → the pinned block is
absent from the working-tree file; snapshot → superseded; any anchor oid → the
object is no longer in the repository). A thread on a commit that is not a snapshot never
goes stale while its commit exists, and the orphan classifier covers it, except that a
thread a follow carried onto a copy whose code at its lines differs from the code it was
written on stays stale until a follow brings it back; once the commit is collected the excerpt
is the only surviving copy of the code, and the thread reads stale like any other
collected anchor. Only an object the repository reports absent counts as collected:
a read that fails any other way decides nothing, and the recompute stops with every
marker as it stood. Presence alone decides it for a
current-file thread on lines: an edit elsewhere raises no marker, and neither does deleting
the anchored occurrence while a byte-identical twin survives. Recomputed by the app
when it starts showing a repository and on repo-changed events after that, persisted
only as a last-computed value for the CLI to print, and it can clear again after,
e.g., a branch switch. Not a state; a thread can be `open` and
stale at once.

**Follow** — a thread moving from a commit that left the graph to the rewritten copy
that replaced it, as a rebase or an amend makes one, its lines carried to where its
code now sits. The copy is the one commit with the same author email, author time and
subject, or, for a reworded commit, the one commit from the same author in the same
second with the same changes. With no such copy the thread stays where it was. A
cherry-pick leaves its original in the graph, so a thread on it follows only once that
original leaves. Recorded in the thread's timeline (TRUNK-430).

**Left the graph** — said of a commit the graph capture no longer holds, before ref
visibility is applied, so a commit only a hidden branch reaches has not left it. Not
the Orphaned pill, which is about a thread's anchor failing to resolve.

**Snapshot** — a dangling commit holding the working tree or the index as it stood
when a comment was left on uncommitted work, so the comment has something to anchor
to. One per kind per repo, reused while the tree is unchanged, and **superseded**
once the tree it holds is no longer the current working tree or index. A commit is
a snapshot because Trunk minted it and recorded doing so, never because of what the
commit says about itself: any commit can claim the author snapshots carry, and one
that only claims it is a real commit (TRUNK-193). The exception is an oid a thread
or draft named before Trunk kept that record (review store version 9). The author
still decides staleness for it, so a fetched commit that claims the author and was
commented on before the upgrade still takes a stale marker.

**Snapshot pin** — the keepalive ref under `refs/trunk/review-snapshots/` that holds
a snapshot against `git gc`. Without it the snapshot is collected, the comment
anchored to it drops out of the panel as `CommitGone`, and it reads stale on the CLI.

**Pin sweep** — what reclaims snapshot pins. It may only delete a pin for a
snapshot a thread has *ever* anchored to and none anchors to now. A snapshot that
never carried a thread may belong to a comment still being submitted, so it is
kept until a grace window passes. See
`docs/decisions/2026-08-31-snapshot-pin-sweep.md`.

**Current-file comment** — a comment anchored to the present content of a tracked
file, independent of any pending change. Pins to the content at comment time; the
stale marker arrives when that pinned block no longer occurs anywhere in the file,
not on any edit elsewhere in it, except for a **Whole-file comment**, which goes stale on
any edit. Never re-anchored forward. Takes no comment on a
file the current-file view shows as binary, by the same rule the view applies.

**Whole-file comment** — a comment about a file as a whole rather than any of its
lines, left from the file's Comment action. It names the file and shows no code. On a
commit or a snapshot it targets that file there. On the current file it goes stale on
any edit to the file, a final newline or a line ending included, since no single edit
can be told apart as the one it is about, and it still sits above the file's first line.
A selection that happens to cover every line is a comment on those lines, not this.

**Content pin** — what a current-file comment is attached to: the block of text the
user selected, which occurrence of it they picked (the ordinal), and the line range
it covered when they wrote the comment. The ordinal is a display hint, not an
identity: it clamps to the last surviving occurrence, so deleting an earlier twin
moves the comment onto a different one rather than marking it stale. A different
thing from a **Snapshot pin**, which is a ref holding a commit alive; the word "pin"
carries both senses here.

**Resolved line** — the line a pinned block currently starts at. Written when the
comment is submitted, then rewritten by the same pass that recomputes the stale
marker, so it is current as of that pass rather than as of the file on disk: a repo
edited while Trunk is closed carries the line from before it until the app next
shows that repository. Absent for a thread
with no pin at all, for one whose block a pass found gone (the same condition that
raises the marker for a *pinned* thread, though a snapshot thread goes stale with no
resolved line to lose), and for a comment written before Trunk stored it at submit,
until the next pass fills it in.

**Review CLI** — the Trunk-shipped, fully local command-line tool agents use to list
the reviews visible to it, read one in full, reply to threads, and claim `addressed`.
It inverts the integration dependency: Trunk never connects to an agent; the agent's
process invokes the CLI.

**Review doc** — the agent-addressed markdown rendering of a review, copied to the
clipboard on demand for any review in any state. One rendering of the store, not the
store itself.

**Agent guide**: the procedure `trunk review guide` prints for a coding agent the user
starts in a repository: watch the reviews, find comments already waiting, answer each
comment that asks for an answer, and check the current code before trusting the stale
marker. It shares its freshness and provenance rules with the review doc.

## Object storage

**Loose object**: a Git object stored as a file of its own under `.git/objects/`, named by its
OID. Git writes a new commit, tree or blob loose. Objects that arrive by fetch or clone usually
come as a pack, and `git gc` gathers loose ones into one.

**Pack**: one file under `.git/objects/pack/` holding many objects together, compressed against
each other, with a `.idx` file beside it that locates each object.

## Worktrees (TRUNK-378, 2026-10-19; TRUNK-380, 2026-10-28)

A worktree here is a checkout. Elsewhere in this file "worktree status" and
`worktree_dirty` mean the state of a checkout's files, not this.

**Main worktree**: the checkout `git init` or `git clone` made, the one the repository's
git directory belongs to. A bare repository has none. Git refuses to remove it
(`git help worktree`).

**Linked worktree**: an extra checkout of the same repository, made by `git worktree add`,
sharing its objects and refs, with its own HEAD and index under
`.git/worktrees/<name>`. Its branch is a branch in use by a worktree. Removing a linked
worktree deletes its directory, so `git worktree remove` refuses without `--force` when it
has uncommitted changes or untracked files, or contains submodules. It also refuses when
the worktree's `.git` file does not point back at its entry. A locked worktree needs `--force` twice.

**Branch in use by a worktree**: a branch a worktree has checked out, is rebasing
(including one a rebase with `--update-refs` will move), or is bisecting. Git refuses to
delete it, switch to it, or by default fetch into it. That holds while the worktree's
directory is missing, as when it sits on an unmounted drive, until `git worktree prune`
(which `git gc` runs) drops an unlocked worktree's entry. A locked one is never pruned.

## Repositories on other machines

**Machine**: the computer a repository lives on when it is not the one the window runs
on. It is the word the UI uses for it, and it goes by its name on the user's tailnet,
the first label of its Tailscale name, as in the tab "atlas on delta" (João, 2026-12-03). Inside its machine group,
whose chip names the machine, the tab shows "atlas". Not a host, which here is a
service that keeps repositories and takes pushes.

**Repository on another machine**: a repository Trunk shows from a machine other than the
one its window runs on. The window names it `tailnet://<machine><absolute path>`, where
`<machine>` is that machine's name on the user's tailnet. Its commands run on
that machine, in the Trunk installed there. Not a Git remote, which is another repository
this one fetches from and pushes to.

**Viewing machine**: the machine the Trunk window runs on, as opposed to the machine a
repository lives on.

**Sharing**: the per-machine setting that lets the user's other machines open this
machine's repositories with no Trunk window open here. Turned on, a listener runs in the
user's login session and Tailscale Serve forwards Trunk's port to it. Only a Mac with one
account a person signs in to can share. Not Git's sharing of a repository with a remote,
and not macOS's Sharing settings.

**Sharing machine**: the machine whose repositories another machine's window shows,
with sharing turned on; the other side of the viewing machine.

**Unconfirmed write**: a change sent to a repository on another machine, a commit or a
stage for instance, whose connection ended before the machine answered. The machine may
or may not have made it, so Trunk neither calls it failed nor sends it again, and says so
over the repository until the user dismisses it.

**Machine group**: the tab group Trunk makes for a machine's repositories when the first
one opens, named after the machine. The user's arrangement wins over it: a tab moved out
stays out, and ungrouping it stops Trunk making one for that machine (João, 2026-12-07).

## Tabs (TRUNK-552, 2026-12-07, being built)

**Tab group**: tabs gathered in the tab bar under one name and color. A group is open,
folded to its chip (its tabs stay open, only hidden), or closed and kept until the user
forgets it, so all its repositories reopen together. Not a Git concept (João, 2026-12-07).

## Remote operations

**Push recovery prompt** — the persistent in-app surface Trunk shows when a push fails
with an *actionable failure*, offering quick actions that resolve the failure without
leaving the app. Ephemeral app state, scoped to one repo tab; unlike the operation
banner, it is not backed by a git repository state.

**Actionable failure** — a remote-operation failure Trunk can offer a resolving action
for. Currently `non_fast_forward` (local and remote have diverged) only.

**Actionless failure** — a remote-operation failure with no button that fixes it,
e.g. `auth_failure` (missing SSH key, bad credential helper), `remote_error`, or
`no_upstream` (branch was never published — actionless because, under the user's
`push.autoSetupRemote` config, a plain push already sets the upstream). Gets persistent
feedback, no quick actions.

**Diverged push** — a push rejected because the remote branch has commits the local
branch does not, while the local branch also has commits the remote does not. Surfaces as
the `non_fast_forward` error code.

**Lease-protected force push** — Trunk's only force push: `git push --force-with-lease
--force-if-includes`. Both flags are required. `--force-with-lease` alone is unsafe in
Trunk because a silent periodic background fetch refreshes the remote-tracking ref the
lease is validated against; `--force-if-includes` additionally requires that the remote
tip be reachable from the local reflog, proving the user actually integrated that work.
Trunk never issues a bare `--force`.

**Lease refusal** — a lease-protected force push rejected because the local reflog does not
contain the current remote tip: the user fetched remote commits but never integrated them.
Git reports it as `remote ref updated since checkout` or `stale info`, both of which
re-classify as `non_fast_forward`, so the error code alone cannot distinguish a lease refusal
from a first-time divergence — the stderr can. Retrying the force push is a guaranteed no-op
until the user integrates, so Trunk offers no force-push action on a lease refusal.

## Interactive rebase (TRUNK-34, 2026-10-30)

**Rebase range** — the commits an interactive rebase replays: every commit reachable from
HEAD and not from the commit the rebase replays them onto, or every commit reachable from
HEAD when the rebase starts from the root. Interactive Rebase on a commit includes that
commit, so its parent is what the rebase replays onto. Interactive Rebase on a branch
replays onto the fork point, which is not in the range. Trunk refuses a range holding a
merge commit before the editor opens, naming the oldest merge, because a todo of picks
cannot replay one, and refuses it again when the rebase starts, so leaving the merge's row
out of the edited list does not get it through. GitKraken also refuses, as its help states
"No merge commits may exist on the source branch"
(https://help.gitkraken.com/gitkraken-client/interactive-rebase). Starting the rebase is
refused unless the edited list names each commit of the range exactly once and nothing
else, so a commit that landed after the editor opened is never silently dropped.

## Committing (TRUNK-401, 2026-10-30)

**Hook** — a program that git runs at a fixed point of a command, found in `.git/hooks` or
in the directory `core.hooksPath` names, which is how husky installs its own. A commit runs
pre-commit, prepare-commit-msg, commit-msg, reference-transaction and post-commit, and an
amend also runs post-rewrite. The hooks that run before the commit lands on its branch can
refuse it, and those that run after cannot. A repository's own checks live in its hooks: lint-staged
and a commit-message format check are the common ones. A refusal stops the commit, and the
hook's output is what the user reads to learn why.

**Commit signing** — a signature git adds to a commit when `commit.gpgsign` is true, made
with GPG, SSH or X.509 as `gpg.format` names and with the key `user.signingkey` names. A
host that requires signed commits rejects a push that carries an unsigned one.

## Merge conflicts (TRUNK-440, 2026-11-18)

**Conflict markers**: the lines git writes into a conflicted file around each conflict.
`<<<<<<<` opens it with the current side's lines, `=======` separates them from the
incoming side's lines, and `>>>>>>>` closes it. The `diff3` and `zdiff3` styles of
`merge.conflictStyle` add a `|||||||` section holding the base's lines before the separator.
The `conflict-marker-size` attribute sets the run's length, 7 by default. Everything outside
the markers is text git merged on its own. That text can be the work of a merge driver, a
rename or the histogram diff, and a second merge of the three versions does not reproduce it.

**Current and incoming**: the two sides of a conflict as the merge editor names them, ours
and theirs in git's terms. In a rebase or cherry-pick, ours is the commit being built on and
theirs is the commit being replayed.

## Stashing (TRUNK-231, 2026-09-14)

**Staged changes** — what the index holds that HEAD does not. In Trunk this is the whole
of what the Stash action takes: a change the user has not staged is never stashed by it,
and with nothing staged there is no stash to create, only a message asking the user to
stage first. Trunk does not infer what an empty index means (João, 2026-09-14).

**Stash entry**: one saved set of changes in the stash list, addressed by the oid of its
commit rather than by its `stash@{n}` position, because a second window, a terminal, or this
app on another tab can renumber that position between listing an entry and acting on it.
Trunk's Stash action saves staged changes only. A pull safety copy, and git's own autostash
entry, save staged and unstaged changes alike.

**Pull safety copy**: the stash entry "Trunk: changes before pull" that Trunk saves of the
user's tracked changes, staged and unstaged, before git runs a pull on a dirty tree with no
conflicted files. When the pull ends, Trunk drops it unless the pull left behind a rebase in
progress, a merge in progress, git's held merge autostash, or conflicted files that were not
there before, and the pull's message then names the copy it kept. A copy whose fate Trunk
cannot read is kept and named too, and one whose pull was interrupted by Trunk quitting
stays without a message, so an entry with this name does not by itself mean a pull
stranded work. It exists because a pull can leave uncommitted work where git alone does not
give it back: an abort with a rebase in progress and no autostash holding the change throws
the change away, and a rebase directory removed without git applying its autostash leaves
the work reachable only through `git fsck`. When no identity is configured the copy is
signed `Trunk <trunk@localhost>` (João, 2026-10-28).

## Application harness (spec 2026-08-25)

**Application harness** — the Harness that boots the real application headlessly: the real
Svelte component tree mounted in a headless DOM, with `invoke` routed to the real
`#[tauri::command]` functions against a real git repository on disk. Exposes
`setup(options)` and `teardown()`, and hands the test an **application driver**. Distinct
from `TestContext` (`src-tauri/tests/common/context.rs`), the backend-only harness that
already exists and stops below the IPC boundary.

**Application driver** — the test's view of the application's public interface, in gestures
rather than transport: `driver.contextMenu.choose("Interactive Rebase...")`, not an
`invoke` call. Per-domain drivers aggregate under one root, mirroring
`src-tauri/tests/common/drivers/`.

**Join** — the pairing of a frontend call site with the Rust command it names: command
name, argument names, response shape, and error code. Each half is declared separately
(e.g. `RebaseTodo` in `src-tauri/src/commands/interactive_rebase.rs` and in
`src/lib/types.ts`) and nothing today fails when the two disagree.

**Workflow** — a user-visible sequence that crosses the IPC boundary. The unit of admission
to the harness layer: one end-to-end test per workflow. Edge cases, permutations, error
branches and rule variants stay at the base of the pyramid and are never replayed wide.

**Coverage hole** — a workflow where each half is only ever asserted against a hand-written
assumption about the other. Mechanically findable from the `safeInvoke` call sites and what
asserts them.

**Harness residue** — the named classes of correctness a headless DOM cannot observe, and
which therefore still need a human: layout and paint, scroll and virtualization,
WKWebView-specific rendering, native OS chrome, and real pointer gestures. Naming the
residue is what makes "no manual QA for correctness" an honest claim rather than a slogan.

**The `_inner` seam is not the command.** Between an `_inner` function and the frontend sit
the commit-cache write, `app.emit("repo-changed", …)`, the `.to_json()` error flattening and
argument deserialization (see the `start_interactive_rebase` command in
`src-tauri/src/commands/interactive_rebase.rs`). Neither
existing suite exercises that layer.

**Compare** — the A→B diff view between any two commits picked in the graph (TRUNK-1).
Distinct from a single commit's diff (parent(0) vs commit) and from a review range (which
requires ancestry). A compare has no ancestry requirement and is a plain two-tree diff.

**Base / Target** — the two sides of a compare. Base is the left/old side and is the
first-selected commit; Target is the right/new side. Selection order sets direction; the
compare header offers a swap. A contiguous-range compare uses parent(oldest) as Base and
the newest commit as Target, so it shows every selected commit's changes (GitKraken
behavior, João 2026-08-30).

## Time in the frontend (TRUNK-110, 2026-09-02)

**Scheduler** — the seam through which a component schedules a callback for later
(`setTimeout`/`clearTimeout` today; intervals and rAF join under TRUNK-111). Lives in
`src/lib/scheduler.ts`; components read it from Svelte context under an exported key and
fall back to the real one when nothing set it, so a plain mount and the unit suites'
`vi.useFakeTimers` keep working. It also reads monotonic time through `currentTimeMs()`
(`performance.now()` in production), so automatic-fetch deadlines use the same driven
clock as their timers. `now.svelte.ts` supplies wall-clock time for displayed ages.

**Owned timer** — a component's single pending callback, created during initialisation
from `src/lib/owned-timer.ts`. Arming it replaces whatever was pending, destroying the
component cancels it, and arming after destroy does nothing, so no callback can fire
against a component that is gone. It reads the scheduler from context, so the fake
scheduler drives it and a plain mount uses real time. The review panel's three revert
timers and the comment composer's draft autosave are its callers. A bare `setTimeout` in
a component is the leak TRUNK-22 and TRUNK-169 were; the sites still bare are TRUNK-111's
(TRUNK-22, 2026-09-05).

**Fake scheduler** — the harness's double for the scheduler: timers queue instead of firing.
Installed through `mount()`'s `context` option before the root mounts, the same shape as the
transport seam. `flush()` fires whatever is pending now; `elapse()` waits for a timer to be
armed and then fires it, so a test says "the debounce ran" instead of guessing a quiet
window. `elapseUntil()` fires timers while waiting on a condition, for the actions that emit
`repo-changed` more than once; `settled()` runs every refresh out before a gesture a
re-render would disturb. Retires `settle()` and its quiet window.

**Open repositories** — the repositories the app currently has open, mapping the path the
frontend addresses a repository by to where it lives on disk. Commands take a snapshot of it
rather than holding the lock across their work, so a repository closed mid-command still
resolves. The window is the command's own duration. Asking it for a repository it does not
hold is the `not_open` error every command seam owes the frontend, pinned at each seam by
`test_not_open_contract.rs`.

**Graph cache** — the built commit graph held for each open repository. A rebuild writes a
whole entry rather than mutating one, so a reader sees either the graph as it was or the
graph as it now is, never a half-updated one. Per-worktree publication gates, opening
sessions and publication generations prevent an older capture from replacing a newer
graph or reopening a closed cache. Input epochs track local invalidations without
discarding a capture already in progress. A multi-worktree operation publishes each
worktree separately.

**Graph revision** — a monotonically increasing identity for a published graph cache
entry. Change notifications and graph responses carry it. Requests for another page,
search results or graph-indexed statistics name the displayed revision. A cache
replacement can reject an older read before its notification reaches the frontend.

**Remote operation registry** — identity-based reservations for fetch, pull and push,
acquired before spawning a process and held through its exit and graph reconciliation.
Canonical Git common directories serialize aliases and linked worktrees. Background jobs
also require the application-wide permit. A user's fetch, pull or push waits for a background
fetch on its repository rather than failing on it. Cancellation keeps the reservation until
the executing owner joins its process and releases it.

**Stats cache** — the diff stat computed for each commit, per repository, filling the
graph's Diff column. A commit's diff never changes, so an entry is never invalidated,
only dropped wholesale when its repository closes. Filled lazily and only while that
column is visible.
