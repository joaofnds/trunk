# Snapshot pins are reclaimed by a sweep, not pruned at supersession

Status: accepted, 2026-08-31. Supersedes the pruning half of the TRUNK-18 ruling.

## The pin, and why it exists

Commenting on uncommitted work anchors the comment to a *snapshot*: a dangling
commit holding the working tree or index as it stood at comment time. Dangling
commits are what `git gc` collects, so each snapshot is held by a keepalive ref
under `refs/trunk/review-snapshots/`. That ref is its **pin**. Lose the pin and
gc eventually takes the commit; the comment's inline diff then resolves
`CommitGone` and the comment drops out of the panel.

## What was wrong

A snapshot is superseded when the tree changes and the next comment gesture mints
a new one. Pruning the superseded pin at that moment was the original design, and
TRUNK-18 gated it: skip the prune while any thread still anchors to the old
snapshot.

The gate asks a question that cannot be answered at that moment. Submitting a
comment is two separate calls: one mints and pins the snapshot, a later one writes
the thread anchored to it. Between them the snapshot has no thread. A supersession
landing in that gap is told, truthfully, that nothing anchors to the old snapshot,
and prunes a pin whose thread is about to arrive. The check and the deletion are
not atomic either, so the same loss occurs even with the gap closed.

Reachable in practice through a second window on the same repo, a commit-level
note, or the review CLI writing the store while the app submits. Not through the
diff composer alone, which is single-instance and latches its submit button.

Verified by running `git gc --prune=now` in that state: the comment's anchor
commit is genuinely collected.

## The rule

**Supersession never unpins anything.** A pin is deleted only by the sweep, and
only when the store can prove the snapshot is finished with.

"Nothing anchors to it right now" is not that proof, and this is the subtle
part. A snapshot minted for a submit still in flight looks exactly like an
abandoned one: in both cases no thread names it. Any rule that judges a pin by
what anchors to it at the moment of looking will eventually delete a pin whose
comment is on its way.

What distinguishes the two is whether a thread has *ever* anchored:

- **Never anchored.** The snapshot may belong to an unfinished submit. Keep it.
- **Anchored once, no threads now.** Its comments were deleted, the review
  holding them was, or they moved onto a newer snapshot. Garbage — but only
  until it is handed out again.

A snapshot oid is derived from the tree it captures, so reverting the working
tree to an earlier state hands out the same oid a second time. Handing an oid to
a caller therefore always clears the anchored flag: whatever that oid's history,
the caller holding it now is a submit in flight, and a flag left over from the
history would let the sweep reclaim the pin underneath it.

Both facts are written by the operations they describe, in the transactions that
perform them. `ensure_review_snapshot` records the snapshot in the same
transaction that stores its oid, before the oid is returned to any caller.
`submit_thread` marks it anchored in the same transaction that writes the
thread. So a pin cannot be judged against a stale view of either fact.

**Both writers move git and the store together, under one lock.** The sweep
reads the refs, reconciles, decides, deletes refs and drops rows inside one
transaction. Minting pins its ref inside the transaction that records it. The
commit it pins is built before that transaction, because building it reads every
changed file and the whole store would wait. When another writer moved the
repository's latest snapshot in between, minting starts over.

That is the whole safety argument. It has to hold for *every* writer, not just
the sweep: making the sweep atomic while minting still pinned its ref before
writing its row left the same window open, which is how the sixth defect
survived the fifth fix.

### Why nothing is deferred

The sweep used to delete refs after its transaction committed, to keep git I/O
off the store lock. That left a window between deciding a pin was garbage and
acting on it, and the world changes in windows. Four guards were built for it
and all four were defeated by a reproduction:

| Guard | Blind to |
|---|---|
| Two sweeps must agree | A submit spanning both sweeps sees them as one observation |
| The mint timestamp changed | Anchoring writes no timestamp, and the clock is one-second |
| A per-row counter changed | `forget` deletes the row; the replacement restarts the count |
| A never-reused grant id | A ref is pinned before its grant is written, so the store lags the disk |

Six defects in total, each the same shape and each found by a test rather than
by reasoning. The pattern is not bad luck: the invariant spans two stores, git
and SQLite, and every guard was a SQLite-side witness for a git-side fact. Each
new defect appeared wherever a writer touched one store without passing the
other's witness.

The cost the deferral was avoiding turns out to be small. A ref deletion is
0.17ms with loose refs and 0.39ms once they are packed, which is what a repo
looks like after any `gc`: 500 deletions take 83ms loose, 194ms packed. The sweep runs on the blocking pool, never
the async runtime, so it never touches UI latency, and the store's own busy
timeout is five seconds. Holding the mutex across a handful of ref deletions is
cheaper than the machinery it replaced: removing the guards deleted about 140
lines of production code, a schema table, and two columns.

`reconcile` stays, because the record and the refs can still disagree for
reasons that have nothing to do with the sweep — a pin minted before the record
existed, or a ref removed by a manual `gc`.

### Why not two passes

The first version of this required two consecutive sweeps to agree a pin was
unanchored, reasoning that between two sweeps an in-flight submit must have
landed or died. That is false, and QA caught it: a submit that starts after the
first sweep and finishes after the second spans both, so both observations fall
inside one submit's window and the comment still loses its pin. Counting
observations cannot work, because the sweep has no way to see that a submit is
in flight. Only the submit can say so, which is what the record above does.

### The one bound that is time

A snapshot that is never anchored would otherwise be protected forever, so an
abandoned submit would leak a pin. Past `IN_FLIGHT_GRACE_SECS` (one day) a
snapshot that has never carried a thread is reclaimed. This is safe where the
original rule was not: it bounds how long a *single unfinished submit* may hold
a snapshot, not how long the whole system may take to notice something. Generous
on purpose — waiting costs a ref file, being early costs a comment.

A submit can still outlive it: a machine asleep with the composer open, or a
clock stepped forward. So the window is a heuristic, not the guarantee. The
guarantee is that submitting a thread whose snapshot is no longer on record puts
the record back and re-pins the ref, so a late submit repairs what the sweep
took rather than losing its comment. It holds for every snapshot in Trunk's mint
record, and the end of this section names the older ones it misses.

The re-pin covers snapshots only. The store half of a submit cannot tell a
reclaimed pin from an oid that was never a snapshot, since neither has a
`snapshot_pins` row and both come back as restored. So the repair asks Trunk's
own mint record, `minted_snapshots`, in the same transaction, before it writes a
ref. Ungated, the repair pins every commit a thread anchors to, and
`refs/trunk/review-snapshots/` stops naming snapshots.

The gate used to read the commit's author, which git lets any commit claim, so a
fetched commit carrying the snapshot author took a pin it should not have.
TRUNK-193 replaced it with the mint record, `minted_snapshots`, which the mint
path writes: not `pins::mark_minted`, because reconciliation calls that for any
ref in the namespace. The upgrade that created the record seeded it once with
each repo's current snapshot pointers, which only the mint path had written, so
a pointer from before the upgrade is repaired like any later snapshot. The app
also resolves a comment on uncommitted work through the mint path at submit, so
its own late submits land on a recorded snapshot. An older snapshot that only a
thread or draft named at the upgrade is not in the record: once the sweep
reclaims its pin, a late submit does not re-pin it, and the thread can land on a
commit gc will collect.

## What this costs

A pin outlives its threads until a sweep runs, so in the common case until the
next app start, and an abandoned submit's snapshot is held for a day. A pin is a
ref file and a retained commit, and snapshots are only minted when the tree
actually changes, so the cost is bounded and small. Correctness runs the other
way: the failure this replaces silently deletes a comment.

Pins in a repo the user never reopens are never reclaimed, since the sweep runs
only for repos a review command touches.

## Left open

`IN_FLIGHT_GRACE_SECS` is set to a day by judgement, not measurement. It only has
to exceed the longest plausible gap between a comment resolving its snapshot and
submitting its text, which is a user typing a comment. A day is far past that.

## Reconciling the record with the refs

The record and the refs on disk drift. A pin minted before the record existed
has no row. A row survives a ref removed by a manual `gc` or another tool. A
crash between the sweep's decision and its deletions leaves both at once.

So the sweep reconciles first. A ref with no row is **adopted**: it gets a row
with the current mint time, and the ordinary anchor and grace rules decide it
from there. Adoption is not deletion, and the distinction is the whole point —
treating an unknown ref as garbage is exactly the assumption that lost comments
three times over. A row with no ref describes a pin already gone and is dropped.

This is also what reclaims pins from before this feature existed, without ever
assuming an unrecognised ref is safe to delete.

Two ordering rules fall out of it, and both are load-bearing:

- A row is forgotten only after its ref is actually gone, one at a time. Forget
  first and a deletion that fails loses its row, so the next reconciliation
  re-adopts the ref with a fresh mint time, protecting it again on every pass —
  it would never be reclaimed at all.
- Because a row therefore outlives the decision that condemned it, the check
  guarding the deletion compares the *grant id* against the one the decision
  saw, not merely whether a row exists. A row not yet cleared and a genuine
  regrant are otherwise indistinguishable.

A failing deletion does not abort the batch.

## Also fixed

Nothing had ever reclaimed a pin. Deleting a review or a thread left its pins
alive permanently; TRUNK-18 recorded the leak and deferred it.
