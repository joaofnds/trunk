# Trunk: project glossary

The project's domain terms, in the words João uses for them: one vocabulary across
conversation, code, tests, cards and docs. Read it when you start; add a term when you
learn one. A definition a card's acceptance criteria depend on is also inlined on the
card; this file is the shared reference, not hidden required context.

A word for the project's own machinery, a cache, a timer or a kind of test, goes in
[docs/development-terms.md](docs/development-terms.md), so this file stays short enough to
read whole.

## Repository

**SHA**: the hash that names a commit, written as 40 hex digits. Its first few digits
name the commit too, as long as no other commit starts with them.

**Ref**: a name pointing at a commit: a local branch, a remote-tracking branch, a tag, or
a stash entry.

**Remote**: another copy of the repository, which this one fetches from and pushes to under
a short name such as `origin`.

**Remote-tracking branch**: this repository's record of where a branch stood on a remote
at the last fetch or push, such as `origin/main`. Only a fetch, a pull or a push moves it.

**Upstream**: the branch a local branch pulls from by default, as its configuration names
it, usually the remote-tracking branch of the same name. Ahead and behind are counted
against it.

**HEAD**: the commit, and usually the branch, that is checked out.

**Detached HEAD**: HEAD on a commit and on no branch, as after checking out a tag or an
old commit. A commit made there is on no branch until the user makes one.

**Merge base**: the newest commit that two lines of history share. A merge compares each
side with it to find what that side changed.

**Fast-forward**: moving a branch ahead to a commit that already descends from it, which
needs no merge commit.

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

**Discard**: throw a file's unstaged change away, so the working tree holds the file as the
index does, and delete an untracked file. What is staged stays. Git keeps no copy of what
is discarded.

**Conflicted file**: a file a merge, rebase or cherry-pick could not combine. The index
holds its versions apart until it is resolved, and the working tree holds it with
conflict markers around each conflict, so it is neither staged nor unstaged.

**Ignored path**: a working-tree path a `.gitignore` rule matches and the index does not
track. Changes to it change nothing git shows.

**Submodule**: another repository checked out in a folder of this one, which records only
the commit it should be at.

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

**Lane**: a vertical swimlane in the graph column, identified by an integer column index
(0 = leftmost). One lane holds at most one chain at any given row. The terminal app draws
a lane two cells wide.

**HEAD lane**: the lane holding the checked-out commit. Trunk reserves column 0 for it.

**Lane claim**: a commit taking a free column, which happens exactly once per lane and only
at a tip. Every commit below inherits the column until the lane ends and the column is freed
for reuse.

**Lane owner**: the ref on the commit that claimed the lane. It is what the ghost pill names,
and it is not the nearest ref above: a column reused by a later branch, or a tag pointing
inside someone else's lane, are both nearer without owning anything. A lane claimed by a tag
is owned by that tag, which is how a line whose branch was deleted keeps a name. HEAD
owns no lane while no branch is checked out, because it names one commit and not a line.

**Rail**: the drawn line connecting a commit to its parent in the graph column. A rail
runs down a lane and curves across to another when the parent sits in a different one. The
dot marks the commit; the rail is what joins one dot to the next.

**Node**: the dot on a commit's row in its lane: filled for a commit, hollow for a merge, a
square for a stash, a dotted circle for the WIP row.

**Pill**: the label naming a commit's refs on its row, coloured by the lane of the commit it
names.

**Graph pan**: the horizontal offset that scrolls the graph column through lanes too far
right to fit in it, so no lane is unreachable when the column is narrow. Rails move with it
and fade at the column's edges; a dot whose lane has panned past an edge stays visible,
pulled in to that edge, so every commit on screen keeps its mark. Past its end in either
direction, a swipe scrolls the table instead.

**Message pan**: the horizontal offset that slides the commit summaries in the Message
column to the left, so a summary cut off at the column's edge can be read to its end
without widening the column. Every summary moves by the same offset, and the pan ends
where the longest cut summary on screen ends; past that end in either direction, as with
the Graph pan, a swipe scrolls the table.

**Linear continuation**: a commit chain connected to a given commit by unbroken first-parent
links, with no intervening fork. A branch that is strictly ahead of another on the same line
is a linear continuation of it; a diverged branch is not.

**Tracking pair**: a local branch and the remote-tracking ref named by its
`branch.<name>.merge` upstream configuration, e.g. `main` and `origin/main`. A remote-tracking
ref that is not that branch's configured upstream is not its tracking pair, however similar
the name.

**Hidden ref**: a ref the user has switched off in the sidebar. It leaves the graph as in
GitKraken: its pill goes, and so does every commit only hidden refs reach, so the rest of
the history is laid out and colored as if the ref did not exist. The repository is
untouched. HEAD's own branch cannot be hidden, because the HEAD lane and the WIP row stand
on it (João, 2026-09-02).

**Ref visibility**: which refs of a repository are hidden, restored when the repository
opens. It names each hidden ref on its own. Hiding a section or a remote hides each row
under it and is no rule of its own, because a rule would hide a row whose own eye says it
is shown, and lifting it would bring back rows the user had hidden one by one
(João, 2026-09-02).

## Visual regression

**Visual baseline**: a committed screenshot of part of the real app as WebKit draws it
(`tests/visual/baselines/`): the graph column over one fixture repository, the design
catalog, or a staging panel footer. Unlike a render golden it records
paint, so it sees a rail that is in the markup but not on screen. A pixel that differs from the
baseline, by more than two machines draw the same thing apart, is a break until it
is accepted with a reason. The user accepts it, or, for the catalog alone, whoever makes a
change the user directed (`docs/visual-regression.md`).

## Diff surfaces

**Content mode**: the one choice for every diff between **hunk mode**, which shows changed
hunks with context, and **full-file mode**, which shows the whole file. A current-file view
is always full-file, as its entry below says.

**Current-file view**: the diff pane showing a tracked file's present content rather than a
diff, opened from the file finder that a review's "Comment on a File" action brings up. It is
where a current-file comment is written. It shows the file's content and never its changes,
even for a file with pending changes, so there are no hunks to choose between: it is always
full-file and offers no content-mode toggle.

**Hunk**: one run of changed lines in a file's diff, with the unchanged lines around it for
context. A hunk action (staging, unstaging or discarding a hunk or some of its lines) acts on
the hunk as the view showed it. When the file has changed since and no longer holds that
hunk, the action changes nothing and the diff reloads to show the file as it is. Staging or
unstaging a hunk moves its lines alone and leaves the file's other hunks where they were.

**Old path**: where a renamed file came from. A commit's diff, a compare and the staged
changes pair a rename. Unstaged changes do not, as in git, so a file renamed only in the
working tree shows as one deleted and one untracked. The file's before side is read by the
old path, because the older commit has it only under that name.

**Rendered view**: the diff pane's markdown mode: both sides of a `.md` file are read at
their revs, parsed into blocks, and shown as one document with the changed blocks tinted
or word-marked, rather than as source lines.

**Compare**: the A→B diff view between any two commits picked in the graph.
Distinct from a single commit's diff (parent(0) vs commit) and from a review range (which
requires ancestry). A compare has no ancestry requirement and is a plain two-tree diff.

**Base / Target**: the two sides of a compare. Base is the left/old side and is the
first-selected commit; Target is the right/new side. Selection order sets direction; the
compare header offers a swap. A contiguous-range compare uses parent(oldest) as Base and
the newest commit as Target, so it shows every selected commit's changes (GitKraken
behavior, João 2026-08-30).

## Blame and history

**Blame**: for each line of a file at one revision, the commit that last changed it,
with its author and date. A line the working tree or the index changed reads as not
committed yet. A line a stash saved reads as stashed, with the staged or unstaged layer
it was saved from, since the stash's own commits record who stashed it and when rather
than who wrote it. With ignored revisions, a line is credited to the commit before the
ignored one, and the credit marks that it passed over one. Once the reader turns on
ignoring whitespace, a line whose last change only touched whitespace is credited to the
commit before that change. What the reader turns on holds per repository.

**Moved line**: a line a commit moved to another place in the same file without
changing it. Blame credits it to the commit that moved it until the reader turns on
detecting moves, which credits the commit that wrote it.

**Copied line**: a line a commit moved or copied from another file that the same commit
changed. Once the reader turns on detecting copies, blame credits the commit that wrote
the line in that file, and the credit names the file. Detecting copies detects moves too,
as git does.

**Ignore list**: a file of commits blame passes over, one SHA a line, such as the
commits that only reformatted the code. Trunk applies the lists `blame.ignoreRevsFile`
names in the user's git configuration, as git does, and the one many repositories keep
at their root as `.git-blame-ignore-revs`, as GitHub does. Where git cannot read a list,
the reader can blame without any in that repository until Trunk is next launched.

**File history**: every commit that changed a file, from a revision back, newest first,
following the file through its renames. A rename is an entry of its own, and each entry
names the path the file had in that commit. Merge commits are left out, as `git log
--follow` leaves them out in the user's terminal.

**Shown file**: a file as one side of a view displays it, the version a commit holds,
the index's, the working tree's, a stash's or a review snapshot's. Blame and history
read the shown file, so one path can credit different authors on the two sides of a
diff.

**History start** (of a shown file): a commit the file's history reads back from,
with the path the file has in that commit, shown as From and its SHA. A commit's file
starts from HEAD, under the name the file has there now, wherever that history lists the
commit's change, so the file's history reads the same from every commit in it. A commit
HEAD does not reach starts from itself. A shown file sits on one start, or on several while a merge is in progress, HEAD and each commit being
merged. A press whose lines came from more than one of them lists no history and says
so, since no one history holds them. A shown file that no commit holds yet has none.

**Uncommitted change**: work no commit holds yet, standing between a shown file and its
history starts, named by where it is kept: Staged in the index, Unstaged in the working
tree, Untracked for a file Git does not track, Stashed for a stash's saved work, read as
one change, or Kept by a review for what a review's snapshot keeps. A line one wrote, or
a block one moved, is credited to the change rather than to an author. A line's history
lists only the commits below the change, titled Committed changes, since the change's
own diff shows what it did.

**Version** (of a file): the whole file as one commit in its history left it, with that
commit's change marked and the text it replaced on the removed side. The reader steps
from a version to the next older or newer one in the file history.

**Changed files** (of a version): every file the version's commit changed, the one the
history follows among them. The reader steps to another to read it as that commit left
it, and the file history stays on its own file, so stepping back up or down the history
returns to it.

**Marked change** (of a file history): the listed change that is on screen, the version
read or else the one the diff the history was opened from shows. A diff of uncommitted
work is no commit's, so the history lists that work above the newest commit and marks it.

**Before this change**: from a line's credit, the file as it stood just before the
credited commit, under the path it had then, at the line that stood where the credited
line is. Pressing the credit itself shows the version the credited commit left. Both list
the history of the file the reader was on, and differ only in the change they mark. Back
to diff returns to the diff the reader started from.

**Blame column**: the blame of every line a diff shows, a commit's or the staged or
unstaged changes, in a column before the line numbers, or between the two halves of the
split layout. Adjacent lines one commit last changed on the same side of the change form
a run, named once at its first line and again at the top of the view when the run starts
above it. Between the halves an unchanged line names its author once, and a changed one
names who wrote the old text, then who wrote the new. Pressing a run shows the version
its commit left. Lines no commit holds yet form runs of their own, named Uncommitted, or
Stashed in a comparison with a stash, with the staged or unstaged layer they sit in, and
open nothing. A stash shown on its own has no column. The column credits one file and
reads it again when the diff reloads. It is one choice for every diff, so it stays open
from file to file and in the versions of a history until the reader closes it.

**Author color**: the color of an author's disc in the blame column, which tells them
from the file's other authors at a glance. A name asks for the same color in every file,
and where two of a file's authors ask for one, the second takes another, so two share a
color only in a file with more than eight. Resting the pointer on a run lights every run
its author wrote.

**Line history**: every commit that changed a chosen range of lines, newest first,
following the lines as they move inside the file and through its renames, each showing
only its change to them. The reader asks for it from lines selected in a commit's diff,
read at the side of the diff they were selected on, so removed lines are read from the
commit before. A commit that only removed lines inside the range is listed, and says so.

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

## Dates

**Relative date**: how long ago a commit was made, written short (`5m ago`, `2d ago`,
`just now`). The app shows every commit's date this way.

**Exact date**: the full local date and time behind a relative date, GitHub-style:
medium date + long time with the GMT offset (e.g. `Aug 30, 2026, 6:07:23 PM GMT-3`),
in the user's locale and timezone. Resting the pointer on a relative date shows it.

## Reviews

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

**Active review**: the single review, per repo, that comment gestures land in; may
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

**Thread**: one anchored root comment plus a flat, one-level list of replies.
The selection is the thread; replies carry no anchors and no states.

**Thread states**: `open` (default at creation, so held threads carry
states too), `addressed` (the agent's claim, settable via CLI), `done`
(user-confirmed fixed), `dismissed` (user withdrew or rejected the comment). State
lives on the thread. The CLI may only move `open → addressed`; the UI may move
`open|addressed → done|dismissed`, `addressed → open`, and `done|dismissed → open`;
nothing reaches `addressed` from the UI, because it is the agent's claim by definition.
Text edits never change state. Attribution is by channel: UI = human, CLI = agent.

**Settled thread**: a thread that is `done` or `dismissed`, which waits on nobody.
One that is `open` or `addressed` still needs the user. A review is settled when
none of its sent threads needs the user.

**Unread thread**: a thread holding an agent reply the review panel has not yet
shown the user, meaning drawn in view in the panel while the app window has
focus. Not a state: an agent can answer without moving the thread, so unread is
counted apart from the state tallies.

**State change**: one move of a thread's state, kept in the thread's history: the
state it moved to, the channel that moved it, when, and for an agent's claim the
commit it named as the fix (`trunk review address --commit`). The card shows each
change between the replies it came between and sums up the latest in its header.
The history is a record for display only; the thread's own state stays the truth.

**Stale marker**: an orthogonal, derived flag on a thread whose pinned content no
longer occurs on the surface the thread targets (current-file → the pinned block is
absent from the working-tree file; snapshot → the thread's file no longer reads as the
snapshot captured it, or, for a thread on the uncommitted changes as a whole, the
snapshot is superseded; any anchor oid → the object is no longer in the repository). A
thread on a commit that is not a snapshot never goes stale while its commit exists, and
the orphan classifier covers it, except that a thread a follow carried onto a copy whose
code at its lines differs from the code it was written on stays stale until a follow
brings it back; once the commit is collected the excerpt is the only surviving copy of
the code, and the thread reads stale like any other
collected anchor. Only an object the repository reports absent counts as collected:
a read that fails any other way decides nothing, and the recompute stops with every
marker as it stood. A working file that is there and will not read decides nothing for
the threads on it, which keep their marker while the others are recomputed. Presence
alone decides it for a
current-file thread on lines: an edit elsewhere raises no marker, and neither does deleting
the anchored occurrence while a byte-identical twin survives. Recomputed by the app
when it starts showing a repository and on repo-changed events after that, persisted
only as a last-computed value for the CLI to print, and it can clear again after,
e.g., a branch switch. Not a state; a thread can be `open` and
stale at once.

**Follow**: a thread moving from a commit that left the graph to the rewritten copy
that replaced it, as a rebase or an amend makes one, its lines carried to where its
code now sits. The copy is the one commit with the same author email, author time and
subject, or, for a reworded commit, the one commit from the same author in the same
second with the same changes. With no such copy the thread stays where it was. A
cherry-pick leaves its original in the graph, so a thread on it follows only once that
original leaves. Recorded in the thread's timeline.

**Left the graph**: said of a commit the graph capture no longer holds, before ref
visibility is applied, so a commit only a hidden branch reaches has not left it. Not
the Orphaned pill, which is about a thread's anchor failing to resolve.

**Snapshot**: a dangling commit holding the working tree or the index as it stood
when a comment was left on uncommitted work, so the comment has something to anchor
to. One per kind per repo, reused while the tree is unchanged, and **superseded**
once the tree it holds is no longer the current working tree or index. A comment
on uncommitted work moves its kind's older threads onto the newest snapshot, each one
whose lines, and the uncommitted change they are part of, read there as they did. A
thread whose code changed or was committed stays on the snapshot it was written on, and
so does one on the changes as a whole. A commit is a snapshot because Trunk minted it and
recorded doing so, never because of what the commit says about itself: any commit can
claim the author snapshots carry, and one that only claims it is a real commit. The
exception is an oid a thread or draft named before Trunk kept that record (review store
version 9). The author still decides staleness for it, so a thread left before the
upgrade on a fetched commit that claims the author takes a stale marker once its file
reads differently.

**Current-file comment**: a comment anchored to the present content of a tracked
file, independent of any pending change. Pins to the content at comment time; the
stale marker arrives when that pinned block no longer occurs anywhere in the file,
not on any edit elsewhere in it, except for a **Whole-file comment**, which goes stale on
any edit. Never re-anchored forward. Takes no comment on a
file the current-file view shows as binary, by the same rule the view applies.

**Whole-file comment**: a comment about a file as a whole rather than any of its
lines, left from the file's Comment action. It names the file and shows no code. On a
commit or a snapshot it targets that file there. On the current file it goes stale on
any edit to the file, a final newline or a line ending included, since no single edit
can be told apart as the one it is about, and it still sits above the file's first line.
A selection that happens to cover every line is a comment on those lines, not this.

**Review CLI**: the Trunk-shipped, fully local command-line tool agents use to list
the reviews visible to it, read one in full, reply to threads, and claim `addressed`.
It inverts the integration dependency: Trunk never connects to an agent; the agent's
process invokes the CLI.

**Review doc**: the agent-addressed markdown rendering of a review, copied to the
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

## Worktrees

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

## Tabs

**Tab group**: tabs gathered in the tab bar under one name and color. A group is open,
folded to its chip (its tabs stay open, only hidden), or closed and kept until the user
forgets it, so all its repositories reopen together. Not a Git concept (João, 2026-12-07).

## Remote operations

**Diverged push**: a push rejected because the remote branch has commits the local
branch does not, while the local branch also has commits the remote does not.

**Lease-protected force push**: Trunk's only force push: `git push --force-with-lease
--force-if-includes`. Both flags are required. `--force-with-lease` alone is unsafe in
Trunk because a silent periodic background fetch refreshes the remote-tracking ref the
lease is validated against; `--force-if-includes` additionally requires that the remote
tip be reachable from the local reflog, proving the user actually integrated that work.
Trunk never issues a bare `--force`.

**Lease refusal**: a lease-protected force push rejected because the local reflog does not
contain the current remote tip: the user fetched remote commits but never integrated them.
Git reports it as `remote ref updated since checkout` or `stale info`. The same force push is
refused again until the user integrates those commits, so Trunk offers a pull there and no force
push.

## Rebase

**Rebase**: replay commits onto another commit, each as a new commit that makes the same
change.

**Rebase action**: what an interactive rebase does with a commit of its range. Pick replays
it as it is. Reword replays it under another message. Squash folds it into the commit
before it. Drop leaves it out.

**Autostash**: git setting the uncommitted changes aside while a rebase or a merge runs and
putting them back when it ends, when `rebase.autoStash` or `merge.autoStash` asks for it.
Trunk does the same around a checkout whose files the changes are in the way of, once the
user agrees, and keeps the stash entry where they conflict with what was checked out.

**Rebase range**: the commits an interactive rebase replays: every commit reachable from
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

## Committing

**Amend**: replace the commit HEAD is on with a new one that also holds what is staged,
under the message as edited. The replaced commit leaves the branch.

**Cherry-pick**: make a commit on HEAD that repeats the change another commit made.

**Revert**: make a commit that takes back the change an earlier commit made. The earlier
commit stays in the history.

**Reset**: move the checked-out branch to another commit. A soft reset keeps the index and
the working tree, a mixed one puts the index back as that commit has it, and a hard one
puts the working tree back too, which throws uncommitted changes away.

**Undo**: take back the last thing done here, the newest commit or the deletion of a
branch. Undoing a commit is a soft reset to its parent, so its changes are staged again.
Trunk undoes no merge commit and no repository's first commit. **Redo** puts back what the
undo took, for as long as HEAD has not moved. A commit is neither undone nor redone while a
merge, rebase, cherry-pick or revert is unfinished, since its changes would join that one's
commit.

**Empty commit**: a commit that changes no file.

**Hook**: a program that git runs at a fixed point of a command, found in `.git/hooks` or
in the directory `core.hooksPath` names, which is how husky installs its own. A commit runs
pre-commit, prepare-commit-msg, commit-msg, reference-transaction and post-commit, and an
amend also runs post-rewrite. The hooks that run before the commit lands on its branch can
refuse it, and those that run after cannot. A repository's own checks live in its hooks: lint-staged
and a commit-message format check are the common ones. A refusal stops the commit, and the
hook's output is what the user reads to learn why.

**Commit signing**: a signature git adds to a commit when `commit.gpgsign` is true, made
with GPG, SSH or X.509 as `gpg.format` names and with the key `user.signingkey` names. A
host that requires signed commits rejects a push that carries an unsigned one.

## Operations in progress

**Operation in progress**: what git has begun in a worktree and leaves for the user to
finish or abort: a merge, a rebase, a cherry-pick, a revert, a bisect or `git am`. Trunk
starts and ends the first four. It shows a bisect and `git am`, which only a terminal
starts and ends. Trunk refuses a force push during any of them.

**Bisect**: a search of the history for the commit that brought a change in. Git checks out
a commit between one the user calls good and one they call bad, asks which it is, and
halves what is left. `git bisect reset` ends it and checks out what was there before.

**Applying patches** (`git am`): making a commit of each patch in a mailbox, the form
patches sent by email come in. A patch that does not apply stops it until the user
continues, skips that patch or aborts.

## Merge conflicts

**Conflict markers**: the lines git writes into a conflicted file around each conflict.
`<<<<<<<` opens it with the current side's lines, `=======` separates them from the
incoming side's lines, and `>>>>>>>` closes it. The `diff3` and `zdiff3` styles of
`merge.conflictStyle` add a `|||||||` section holding the base's lines before the separator.
The `conflict-marker-size` attribute sets the run's length, 7 by default. Everything outside
the markers is text git merged on its own. That text can be the work of a merge driver, a
rename or the histogram diff, and a second merge of the three versions does not reproduce it.

**Conflict stop**: git halting a merge, rebase or pick at a commit whose changes conflict,
and leaving the user to resolve the conflicted files and continue, skip or abort. It is an
expected outcome and not a failure. A command git refuses to start is a refusal, even when
its message says "conflict".

**Current and incoming**: the two sides of a conflict as the merge editor names them, ours
and theirs in git's terms. In a rebase or cherry-pick, ours is the commit being built on and
theirs is the commit being replayed.

## Stashing

**Staged changes**: what the index holds that HEAD does not. In Trunk this is the whole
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
there before, and the pull's message then names the copy it kept. A pull still runs when
the copy cannot be saved, and its message then says why. A copy whose fate Trunk
cannot read is kept and named too, and one whose pull was interrupted by Trunk quitting
stays without a message, so an entry with this name does not by itself mean a pull
stranded work. It exists because a pull can leave uncommitted work where git alone does not
give it back: an abort with a rebase in progress and no autostash holding the change throws
the change away, and a rebase directory removed without git applying its autostash leaves
the work reachable only through `git fsck`. When no identity is configured the copy is
signed `Trunk <trunk@localhost>` (João, 2026-10-28).
