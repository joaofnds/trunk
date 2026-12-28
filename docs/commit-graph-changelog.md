# Commit graph: accepted layout changes

Each entry records a deliberate change to the pinned layout, and why it was accepted.
Written by `scripts/graph-accept.sh`; see `.claude/rules/commit-graph.md`.

## 2026-08-05

milestone 1 remediation: the JSON layout export was specced but never built; generating it for the existing 33 fixtures. No layout changed.

Changed goldens:

    ?? src-tauri/tests/goldens/

## 2026-08-05

milestone 2: adds the 05-graph-merges fixture generator (13 fixtures) covering spec AC-2's gap list, widened to target named mutation survivors — MergeLeft, ForkLeft and the leftward spiral had no fixture in the corpus. New goldens only; no existing layout changed.

Changed goldens:

    ?? src-tauri/tests/goldens/

## 2026-08-05

milestone 2: the paginated slice golden for 12-pagination-boundary, missed by the previous run because the accept filter did not match every_paged_fixture.

Changed goldens:

    ?? src-tauri/tests/goldens/

## 2026-08-05

adds 14-spiral-right-before-left, the only geometry that distinguishes find_free_column_near's rightward step from its leftward one (`placement/lanes.rs`). New golden only; no existing layout changed.

Changed goldens:

    ?? src-tauri/tests/goldens/exports/merge-14-spiral-right-before-left.json
    ?? src-tauri/tests/goldens/graph/merge-14-spiral-right-before-left.txt

## 2026-08-05

milestone 3: adds lane-13-tall-linear, a 30-commit chain past jsdom's 22-row cap, so a dropped render viewport stub turns a golden red instead of silently truncating. New goldens only; no existing layout changed.

Changed goldens:

    ?? src-tauri/tests/goldens/exports/lane-13-tall-linear.json
    ?? src-tauri/tests/goldens/graph/lane-13-tall-linear.txt

## 2026-08-06

milestone 3: first render goldens for the corpus, one per export at wipCount 0 plus one per dirty fixture at its own wipCount.

Changed goldens:

    ?? src/__tests__/goldens/graph-render/lane-01-behind-only.txt
    ?? src/__tests__/goldens/graph-render/lane-02-local-ahead-no-remote.txt
    ?? src/__tests__/goldens/graph-render/lane-03-detached-old.txt
    ?? src/__tests__/goldens/graph-render/lane-04-tiebreak-upstream-vs-topic.txt
    ?? src/__tests__/goldens/graph-render/lane-05-diverged.txt
    ?? src/__tests__/goldens/graph-render/lane-06-tag-only-chain.txt
    ?? src/__tests__/goldens/graph-render/lane-07-tag-on-unpulled.txt
    ?? src/__tests__/goldens/graph-render/lane-08-stash-on-tip-behind.txt
    ?? src/__tests__/goldens/graph-render/lane-09-branch-point-below-head.txt
    ?? src/__tests__/goldens/graph-render/lane-10-two-remotes.txt
    ?? src/__tests__/goldens/graph-render/lane-11-merge-in-head-chain.txt
    ?? src/__tests__/goldens/graph-render/lane-12-author-vs-committer.txt
    ?? src/__tests__/goldens/graph-render/lane-13-tall-linear.txt
    ?? src/__tests__/goldens/graph-render/merge-01-octopus-merge.txt
    ?? src/__tests__/goldens/graph-render/merge-02-criss-cross.txt
    ?? src/__tests__/goldens/graph-render/merge-03-merge-of-merges.txt
    ?? src/__tests__/goldens/graph-render/merge-04-three-topics.txt
    ?? src/__tests__/goldens/graph-render/merge-05-sequential-merges.txt
    ?? src/__tests__/goldens/graph-render/merge-06-merge-second-parent-newer.txt
    ?? src/__tests__/goldens/graph-render/merge-07-fork-sibling-older.txt
    ?? src/__tests__/goldens/graph-render/merge-08-fork-sibling-newer.txt
    ?? src/__tests__/goldens/graph-render/merge-09-column-saturation.txt
    ?? src/__tests__/goldens/graph-render/merge-10-merge-parent-left.txt
    ?? src/__tests__/goldens/graph-render/merge-11-fork-in-left.txt
    ?? src/__tests__/goldens/graph-render/merge-12-pagination-boundary.txt
    ?? src/__tests__/goldens/graph-render/merge-13-freed-column-left.txt
    ?? src/__tests__/goldens/graph-render/merge-14-spiral-right-before-left.txt
    ?? src/__tests__/goldens/graph-render/stash-01-clean-inline.txt
    ?? src/__tests__/goldens/graph-render/stash-02-dirty-tracked.txt
    ?? src/__tests__/goldens/graph-render/stash-02-dirty-tracked.wip.txt
    ?? src/__tests__/goldens/graph-render/stash-03-dirty-untracked.txt
    ?? src/__tests__/goldens/graph-render/stash-03-dirty-untracked.wip.txt
    ?? src/__tests__/goldens/graph-render/stash-04-dirty-staged.txt
    ?? src/__tests__/goldens/graph-render/stash-04-dirty-staged.wip.txt
    ?? src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.txt
    ?? src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.wip.txt
    ?? src/__tests__/goldens/graph-render/stash-06-ignored-stays-inline.txt
    ?? src/__tests__/goldens/graph-render/stash-07-multi-stash-clean.txt
    ?? src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.txt
    ?? src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.wip.txt
    ?? src/__tests__/goldens/graph-render/stash-09-topic-above-parent.txt
    ?? src/__tests__/goldens/graph-render/stash-10-topic-below-parent.txt
    ?? src/__tests__/goldens/graph-render/stash-11-stash-parent-mid-chain.txt
    ?? src/__tests__/goldens/graph-render/stash-12-orphan-stash.txt
    ?? src/__tests__/goldens/graph-render/stash-13-detached-head.txt
    ?? src/__tests__/goldens/graph-render/stash-14-merge-tip.txt
    ?? src/__tests__/goldens/graph-render/stash-15-backdated-stash.txt
    ?? src/__tests__/goldens/graph-render/stash-16-bare-repo.git.txt
    ?? src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.txt
    ?? src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.wip.txt
    ?? src/__tests__/goldens/graph-render/stash-18-many-files.txt
    ?? src/__tests__/goldens/graph-render/stash-18-many-files.wip.txt
    ?? src/__tests__/goldens/graph-render/stash-19-two-backdated.txt
    ?? src/__tests__/goldens/graph-render/stash-20-stash-on-stash.txt
    ?? src/__tests__/goldens/graph-render/stash-21-tagged-stash.txt

## 2026-08-06

milestone 3: adds two WIP render variants that split the dashed WIP connection — lane-01-behind-only for the settled unpulled-chain shape, stash-14-merge-tip for the inline-stash one, which also carries all four node shapes.

Changed goldens:

    ?? src/__tests__/goldens/graph-render/lane-01-behind-only.txt
    ?? src/__tests__/goldens/graph-render/lane-01-behind-only.wip.txt
    ?? src/__tests__/goldens/graph-render/lane-02-local-ahead-no-remote.txt
    ?? src/__tests__/goldens/graph-render/lane-03-detached-old.txt
    ?? src/__tests__/goldens/graph-render/lane-04-tiebreak-upstream-vs-topic.txt
    ?? src/__tests__/goldens/graph-render/lane-05-diverged.txt
    ?? src/__tests__/goldens/graph-render/lane-06-tag-only-chain.txt
    ?? src/__tests__/goldens/graph-render/lane-07-tag-on-unpulled.txt
    ?? src/__tests__/goldens/graph-render/lane-08-stash-on-tip-behind.txt
    ?? src/__tests__/goldens/graph-render/lane-09-branch-point-below-head.txt
    ?? src/__tests__/goldens/graph-render/lane-10-two-remotes.txt
    ?? src/__tests__/goldens/graph-render/lane-11-merge-in-head-chain.txt
    ?? src/__tests__/goldens/graph-render/lane-12-author-vs-committer.txt
    ?? src/__tests__/goldens/graph-render/lane-13-tall-linear.txt
    ?? src/__tests__/goldens/graph-render/merge-01-octopus-merge.txt
    ?? src/__tests__/goldens/graph-render/merge-02-criss-cross.txt
    ?? src/__tests__/goldens/graph-render/merge-03-merge-of-merges.txt
    ?? src/__tests__/goldens/graph-render/merge-04-three-topics.txt
    ?? src/__tests__/goldens/graph-render/merge-05-sequential-merges.txt
    ?? src/__tests__/goldens/graph-render/merge-06-merge-second-parent-newer.txt
    ?? src/__tests__/goldens/graph-render/merge-07-fork-sibling-older.txt
    ?? src/__tests__/goldens/graph-render/merge-08-fork-sibling-newer.txt
    ?? src/__tests__/goldens/graph-render/merge-09-column-saturation.txt
    ?? src/__tests__/goldens/graph-render/merge-10-merge-parent-left.txt
    ?? src/__tests__/goldens/graph-render/merge-11-fork-in-left.txt
    ?? src/__tests__/goldens/graph-render/merge-12-pagination-boundary.txt
    ?? src/__tests__/goldens/graph-render/merge-13-freed-column-left.txt
    ?? src/__tests__/goldens/graph-render/merge-14-spiral-right-before-left.txt
    ?? src/__tests__/goldens/graph-render/stash-01-clean-inline.txt
    ?? src/__tests__/goldens/graph-render/stash-02-dirty-tracked.txt
    ?? src/__tests__/goldens/graph-render/stash-02-dirty-tracked.wip.txt
    ?? src/__tests__/goldens/graph-render/stash-03-dirty-untracked.txt
    ?? src/__tests__/goldens/graph-render/stash-03-dirty-untracked.wip.txt
    ?? src/__tests__/goldens/graph-render/stash-04-dirty-staged.txt
    ?? src/__tests__/goldens/graph-render/stash-04-dirty-staged.wip.txt
    ?? src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.txt
    ?? src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.wip.txt
    ?? src/__tests__/goldens/graph-render/stash-06-ignored-stays-inline.txt
    ?? src/__tests__/goldens/graph-render/stash-07-multi-stash-clean.txt
    ?? src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.txt
    ?? src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.wip.txt
    ?? src/__tests__/goldens/graph-render/stash-09-topic-above-parent.txt
    ?? src/__tests__/goldens/graph-render/stash-10-topic-below-parent.txt
    ?? src/__tests__/goldens/graph-render/stash-11-stash-parent-mid-chain.txt
    ?? src/__tests__/goldens/graph-render/stash-12-orphan-stash.txt
    ?? src/__tests__/goldens/graph-render/stash-13-detached-head.txt
    ?? src/__tests__/goldens/graph-render/stash-14-merge-tip.txt
    ?? src/__tests__/goldens/graph-render/stash-14-merge-tip.wip.txt
    ?? src/__tests__/goldens/graph-render/stash-15-backdated-stash.txt
    ?? src/__tests__/goldens/graph-render/stash-16-bare-repo.git.txt
    ?? src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.txt
    ?? src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.wip.txt
    ?? src/__tests__/goldens/graph-render/stash-18-many-files.txt
    ?? src/__tests__/goldens/graph-render/stash-18-many-files.wip.txt
    ?? src/__tests__/goldens/graph-render/stash-19-two-backdated.txt
    ?? src/__tests__/goldens/graph-render/stash-20-stash-on-stash.txt
    ?? src/__tests__/goldens/graph-render/stash-21-tagged-stash.txt

## 2026-08-27

row pitch 26px to 28px: every length in the interface is now a whole number of --u (4px), and 26 was 6.5 units

Changed goldens:

     M src/__tests__/goldens/graph-render/lane-01-behind-only.txt
     M src/__tests__/goldens/graph-render/lane-01-behind-only.wip.txt
     M src/__tests__/goldens/graph-render/lane-02-local-ahead-no-remote.txt
     M src/__tests__/goldens/graph-render/lane-03-detached-old.txt
     M src/__tests__/goldens/graph-render/lane-04-tiebreak-upstream-vs-topic.txt
     M src/__tests__/goldens/graph-render/lane-05-diverged.txt
     M src/__tests__/goldens/graph-render/lane-06-tag-only-chain.txt
     M src/__tests__/goldens/graph-render/lane-07-tag-on-unpulled.txt
     M src/__tests__/goldens/graph-render/lane-08-stash-on-tip-behind.txt
     M src/__tests__/goldens/graph-render/lane-09-branch-point-below-head.txt
     M src/__tests__/goldens/graph-render/lane-10-two-remotes.txt
     M src/__tests__/goldens/graph-render/lane-11-merge-in-head-chain.txt
     M src/__tests__/goldens/graph-render/lane-12-author-vs-committer.txt
     M src/__tests__/goldens/graph-render/lane-13-tall-linear.txt
     M src/__tests__/goldens/graph-render/merge-01-octopus-merge.txt
     M src/__tests__/goldens/graph-render/merge-02-criss-cross.txt
     M src/__tests__/goldens/graph-render/merge-03-merge-of-merges.txt
     M src/__tests__/goldens/graph-render/merge-04-three-topics.txt
     M src/__tests__/goldens/graph-render/merge-05-sequential-merges.txt
     M src/__tests__/goldens/graph-render/merge-06-merge-second-parent-newer.txt
     M src/__tests__/goldens/graph-render/merge-07-fork-sibling-older.txt
     M src/__tests__/goldens/graph-render/merge-08-fork-sibling-newer.txt
     M src/__tests__/goldens/graph-render/merge-09-column-saturation.txt
     M src/__tests__/goldens/graph-render/merge-10-merge-parent-left.txt
     M src/__tests__/goldens/graph-render/merge-11-fork-in-left.txt
     M src/__tests__/goldens/graph-render/merge-12-pagination-boundary.txt
     M src/__tests__/goldens/graph-render/merge-13-freed-column-left.txt
     M src/__tests__/goldens/graph-render/merge-14-spiral-right-before-left.txt
     M src/__tests__/goldens/graph-render/stash-01-clean-inline.txt
     M src/__tests__/goldens/graph-render/stash-02-dirty-tracked.txt
     M src/__tests__/goldens/graph-render/stash-02-dirty-tracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-03-dirty-untracked.txt
     M src/__tests__/goldens/graph-render/stash-03-dirty-untracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-04-dirty-staged.txt
     M src/__tests__/goldens/graph-render/stash-04-dirty-staged.wip.txt
     M src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.txt
     M src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.wip.txt
     M src/__tests__/goldens/graph-render/stash-06-ignored-stays-inline.txt
     M src/__tests__/goldens/graph-render/stash-07-multi-stash-clean.txt
     M src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.txt
     M src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.wip.txt
     M src/__tests__/goldens/graph-render/stash-09-topic-above-parent.txt
     M src/__tests__/goldens/graph-render/stash-10-topic-below-parent.txt
     M src/__tests__/goldens/graph-render/stash-11-stash-parent-mid-chain.txt
     M src/__tests__/goldens/graph-render/stash-12-orphan-stash.txt
     M src/__tests__/goldens/graph-render/stash-13-detached-head.txt
     M src/__tests__/goldens/graph-render/stash-14-merge-tip.txt
     M src/__tests__/goldens/graph-render/stash-14-merge-tip.wip.txt
     M src/__tests__/goldens/graph-render/stash-15-backdated-stash.txt
     M src/__tests__/goldens/graph-render/stash-16-bare-repo.git.txt
     M src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.txt
     M src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.wip.txt
     M src/__tests__/goldens/graph-render/stash-18-many-files.txt
     M src/__tests__/goldens/graph-render/stash-18-many-files.wip.txt
     M src/__tests__/goldens/graph-render/stash-19-two-backdated.txt
     M src/__tests__/goldens/graph-render/stash-20-stash-on-stash.txt
     M src/__tests__/goldens/graph-render/stash-21-tagged-stash.txt

## 2026-08-30

TRUNK-43: a stash whose first parent is the head-lane extension's tip now inlines at column 0, so stash-12-orphan-stash drops to a single lane (max_columns 1, no fork out of 'Add app')

Changed goldens:

     M src-tauri/tests/goldens/exports/stash-12-orphan-stash.json
     M src-tauri/tests/goldens/graph/stash-12-orphan-stash.txt
     M src/__tests__/goldens/graph-render/stash-12-orphan-stash.txt

## 2026-09-02

lane_ref: every commit carries the ref that opened its lane, for the ghost pill

Changed goldens:

     M src-tauri/tests/goldens/exports/lane-01-behind-only.json
     M src-tauri/tests/goldens/exports/lane-02-local-ahead-no-remote.json
     M src-tauri/tests/goldens/exports/lane-03-detached-old.json
     M src-tauri/tests/goldens/exports/lane-04-tiebreak-upstream-vs-topic.json
     M src-tauri/tests/goldens/exports/lane-05-diverged.json
     M src-tauri/tests/goldens/exports/lane-06-tag-only-chain.json
     M src-tauri/tests/goldens/exports/lane-07-tag-on-unpulled.json
     M src-tauri/tests/goldens/exports/lane-08-stash-on-tip-behind.json
     M src-tauri/tests/goldens/exports/lane-09-branch-point-below-head.json
     M src-tauri/tests/goldens/exports/lane-10-two-remotes.json
     M src-tauri/tests/goldens/exports/lane-11-merge-in-head-chain.json
     M src-tauri/tests/goldens/exports/lane-12-author-vs-committer.json
     M src-tauri/tests/goldens/exports/lane-13-tall-linear.json
     M src-tauri/tests/goldens/exports/merge-01-octopus-merge.json
     M src-tauri/tests/goldens/exports/merge-02-criss-cross.json
     M src-tauri/tests/goldens/exports/merge-03-merge-of-merges.json
     M src-tauri/tests/goldens/exports/merge-04-three-topics.json
     M src-tauri/tests/goldens/exports/merge-05-sequential-merges.json
     M src-tauri/tests/goldens/exports/merge-06-merge-second-parent-newer.json
     M src-tauri/tests/goldens/exports/merge-07-fork-sibling-older.json
     M src-tauri/tests/goldens/exports/merge-08-fork-sibling-newer.json
     M src-tauri/tests/goldens/exports/merge-09-column-saturation.json
     M src-tauri/tests/goldens/exports/merge-10-merge-parent-left.json
     M src-tauri/tests/goldens/exports/merge-11-fork-in-left.json
     M src-tauri/tests/goldens/exports/merge-12-pagination-boundary.json
     M src-tauri/tests/goldens/exports/merge-13-freed-column-left.json
     M src-tauri/tests/goldens/exports/merge-14-spiral-right-before-left.json
     M src-tauri/tests/goldens/exports/stash-01-clean-inline.json
     M src-tauri/tests/goldens/exports/stash-02-dirty-tracked.json
     M src-tauri/tests/goldens/exports/stash-03-dirty-untracked.json
     M src-tauri/tests/goldens/exports/stash-04-dirty-staged.json
     M src-tauri/tests/goldens/exports/stash-05-dirty-conflicted.json
     M src-tauri/tests/goldens/exports/stash-06-ignored-stays-inline.json
     M src-tauri/tests/goldens/exports/stash-07-multi-stash-clean.json
     M src-tauri/tests/goldens/exports/stash-08-multi-stash-dirty.json
     M src-tauri/tests/goldens/exports/stash-09-topic-above-parent.json
     M src-tauri/tests/goldens/exports/stash-10-topic-below-parent.json
     M src-tauri/tests/goldens/exports/stash-11-stash-parent-mid-chain.json
     M src-tauri/tests/goldens/exports/stash-12-orphan-stash.json
     M src-tauri/tests/goldens/exports/stash-13-detached-head.json
     M src-tauri/tests/goldens/exports/stash-14-merge-tip.json
     M src-tauri/tests/goldens/exports/stash-15-backdated-stash.json
     M src-tauri/tests/goldens/exports/stash-16-bare-repo.git.json
     M src-tauri/tests/goldens/exports/stash-17-no-stash-dirty.json
     M src-tauri/tests/goldens/exports/stash-18-many-files.json
     M src-tauri/tests/goldens/exports/stash-19-two-backdated.json
     M src-tauri/tests/goldens/exports/stash-20-stash-on-stash.json
     M src-tauri/tests/goldens/exports/stash-21-tagged-stash.json

## 2026-09-02

review of TRUNK-113 fixed two bugs where a lane's stale claim outlived the row that should have replaced it: a HEAD tip behind its tracked upstream named the upstream instead of itself, and a stash reusing a column a branch just freed left that branch's claim for the row below it to inherit. 13 export goldens changed to reflect the corrected lane_ref on those shapes (lane-01/02/03/04/06/07/08/09/10/11/12-*, stash-12-orphan-stash, stash-20-stash-on-stash).

Changed goldens:

     M src-tauri/tests/goldens/exports/lane-01-behind-only.json
     M src-tauri/tests/goldens/exports/lane-02-local-ahead-no-remote.json
     M src-tauri/tests/goldens/exports/lane-03-detached-old.json
     M src-tauri/tests/goldens/exports/lane-04-tiebreak-upstream-vs-topic.json
     M src-tauri/tests/goldens/exports/lane-06-tag-only-chain.json
     M src-tauri/tests/goldens/exports/lane-07-tag-on-unpulled.json
     M src-tauri/tests/goldens/exports/lane-08-stash-on-tip-behind.json
     M src-tauri/tests/goldens/exports/lane-09-branch-point-below-head.json
     M src-tauri/tests/goldens/exports/lane-10-two-remotes.json
     M src-tauri/tests/goldens/exports/lane-11-merge-in-head-chain.json
     M src-tauri/tests/goldens/exports/lane-12-author-vs-committer.json
     M src-tauri/tests/goldens/exports/stash-12-orphan-stash.json
     M src-tauri/tests/goldens/exports/stash-20-stash-on-stash.json

## 2026-09-02

hidden-ref golden variant for lane-05-diverged: first committed bytes for the ref-visibility feature (TRUNK-116). The behaviour test hiding_a_ref_drops_the_rows_only_it_reached already pins what these bytes must mean.

Changed goldens:

    ?? src-tauri/tests/goldens/exports/lane-05-diverged.hidden.json
    ?? src-tauri/tests/goldens/graph/lane-05-diverged.hidden.txt
    ?? src/__tests__/goldens/graph-render/lane-05-diverged.hidden.txt

## 2026-09-20

align clamped graph dots to lane centres and fade rails at the column edge

Changed goldens:

     M src/__tests__/goldens/graph-render/lane-04-tiebreak-upstream-vs-topic.txt
     M src/__tests__/goldens/graph-render/lane-05-diverged.txt
     M src/__tests__/goldens/graph-render/lane-08-stash-on-tip-behind.txt
     M src/__tests__/goldens/graph-render/lane-09-branch-point-below-head.txt
     M src/__tests__/goldens/graph-render/lane-11-merge-in-head-chain.txt
     M src/__tests__/goldens/graph-render/lane-12-author-vs-committer.txt
     M src/__tests__/goldens/graph-render/merge-01-octopus-merge.txt
     M src/__tests__/goldens/graph-render/merge-02-criss-cross.txt
     M src/__tests__/goldens/graph-render/merge-03-merge-of-merges.txt
     M src/__tests__/goldens/graph-render/merge-04-three-topics.txt
     M src/__tests__/goldens/graph-render/merge-05-sequential-merges.txt
     M src/__tests__/goldens/graph-render/merge-06-merge-second-parent-newer.txt
     M src/__tests__/goldens/graph-render/merge-07-fork-sibling-older.txt
     M src/__tests__/goldens/graph-render/merge-08-fork-sibling-newer.txt
     M src/__tests__/goldens/graph-render/merge-09-column-saturation.txt
     M src/__tests__/goldens/graph-render/merge-10-merge-parent-left.txt
     M src/__tests__/goldens/graph-render/merge-11-fork-in-left.txt
     M src/__tests__/goldens/graph-render/merge-12-pagination-boundary.txt
     M src/__tests__/goldens/graph-render/merge-13-freed-column-left.txt
     M src/__tests__/goldens/graph-render/merge-14-spiral-right-before-left.txt
     M src/__tests__/goldens/graph-render/stash-02-dirty-tracked.txt
     M src/__tests__/goldens/graph-render/stash-02-dirty-tracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-03-dirty-untracked.txt
     M src/__tests__/goldens/graph-render/stash-03-dirty-untracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-04-dirty-staged.txt
     M src/__tests__/goldens/graph-render/stash-04-dirty-staged.wip.txt
     M src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.txt
     M src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.wip.txt
     M src/__tests__/goldens/graph-render/stash-07-multi-stash-clean.txt
     M src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.txt
     M src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.wip.txt
     M src/__tests__/goldens/graph-render/stash-09-topic-above-parent.txt
     M src/__tests__/goldens/graph-render/stash-10-topic-below-parent.txt
     M src/__tests__/goldens/graph-render/stash-11-stash-parent-mid-chain.txt
     M src/__tests__/goldens/graph-render/stash-14-merge-tip.txt
     M src/__tests__/goldens/graph-render/stash-14-merge-tip.wip.txt
     M src/__tests__/goldens/graph-render/stash-18-many-files.txt
     M src/__tests__/goldens/graph-render/stash-18-many-files.wip.txt
     M src/__tests__/goldens/graph-render/stash-19-two-backdated.txt

## 2026-09-21

the +N badge reserved 20px while drawing 26px, so a pill's label was truncated against a budget 6px wider than the column really left and overlapped the badge; overflowBadgeWidth is now one function for both the reservation and the render

Changed goldens:

     M src/__tests__/goldens/graph-render/lane-10-two-remotes.txt

## 2026-09-21

the Branch/Tag column now fits its widest ref instead of a fixed 120px default, so the lanes start at the column's real width; and restoring persisted widths no longer overwrites the graph auto-fit, so a graph whose lanes fit its column stops drawing the edge-fade mask that said they ran past it

Changed goldens:

     M src/__tests__/goldens/graph-render/lane-01-behind-only.txt
     M src/__tests__/goldens/graph-render/lane-01-behind-only.wip.txt
     M src/__tests__/goldens/graph-render/lane-02-local-ahead-no-remote.txt
     M src/__tests__/goldens/graph-render/lane-03-detached-old.txt
     M src/__tests__/goldens/graph-render/lane-04-tiebreak-upstream-vs-topic.txt
     M src/__tests__/goldens/graph-render/lane-05-diverged.hidden.txt
     M src/__tests__/goldens/graph-render/lane-05-diverged.txt
     M src/__tests__/goldens/graph-render/lane-06-tag-only-chain.txt
     M src/__tests__/goldens/graph-render/lane-07-tag-on-unpulled.txt
     M src/__tests__/goldens/graph-render/lane-08-stash-on-tip-behind.txt
     M src/__tests__/goldens/graph-render/lane-09-branch-point-below-head.txt
     M src/__tests__/goldens/graph-render/lane-11-merge-in-head-chain.txt
     M src/__tests__/goldens/graph-render/lane-12-author-vs-committer.txt
     M src/__tests__/goldens/graph-render/lane-13-tall-linear.txt
     M src/__tests__/goldens/graph-render/merge-01-octopus-merge.txt
     M src/__tests__/goldens/graph-render/merge-02-criss-cross.txt
     M src/__tests__/goldens/graph-render/merge-03-merge-of-merges.txt
     M src/__tests__/goldens/graph-render/merge-04-three-topics.txt
     M src/__tests__/goldens/graph-render/merge-05-sequential-merges.txt
     M src/__tests__/goldens/graph-render/merge-06-merge-second-parent-newer.txt
     M src/__tests__/goldens/graph-render/merge-07-fork-sibling-older.txt
     M src/__tests__/goldens/graph-render/merge-08-fork-sibling-newer.txt
     M src/__tests__/goldens/graph-render/merge-09-column-saturation.txt
     M src/__tests__/goldens/graph-render/merge-10-merge-parent-left.txt
     M src/__tests__/goldens/graph-render/merge-11-fork-in-left.txt
     M src/__tests__/goldens/graph-render/merge-12-pagination-boundary.txt
     M src/__tests__/goldens/graph-render/merge-13-freed-column-left.txt
     M src/__tests__/goldens/graph-render/merge-14-spiral-right-before-left.txt
     M src/__tests__/goldens/graph-render/stash-01-clean-inline.txt
     M src/__tests__/goldens/graph-render/stash-02-dirty-tracked.txt
     M src/__tests__/goldens/graph-render/stash-02-dirty-tracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-03-dirty-untracked.txt
     M src/__tests__/goldens/graph-render/stash-03-dirty-untracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-04-dirty-staged.txt
     M src/__tests__/goldens/graph-render/stash-04-dirty-staged.wip.txt
     M src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.txt
     M src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.wip.txt
     M src/__tests__/goldens/graph-render/stash-06-ignored-stays-inline.txt
     M src/__tests__/goldens/graph-render/stash-07-multi-stash-clean.txt
     M src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.txt
     M src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.wip.txt
     M src/__tests__/goldens/graph-render/stash-09-topic-above-parent.txt
     M src/__tests__/goldens/graph-render/stash-10-topic-below-parent.txt
     M src/__tests__/goldens/graph-render/stash-11-stash-parent-mid-chain.txt
     M src/__tests__/goldens/graph-render/stash-12-orphan-stash.txt
     M src/__tests__/goldens/graph-render/stash-13-detached-head.txt
     M src/__tests__/goldens/graph-render/stash-14-merge-tip.txt
     M src/__tests__/goldens/graph-render/stash-14-merge-tip.wip.txt
     M src/__tests__/goldens/graph-render/stash-15-backdated-stash.txt
     M src/__tests__/goldens/graph-render/stash-16-bare-repo.git.txt
     M src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.txt
     M src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.wip.txt
     M src/__tests__/goldens/graph-render/stash-18-many-files.txt
     M src/__tests__/goldens/graph-render/stash-18-many-files.wip.txt
     M src/__tests__/goldens/graph-render/stash-19-two-backdated.txt
     M src/__tests__/goldens/graph-render/stash-20-stash-on-stash.txt
     M src/__tests__/goldens/graph-render/stash-21-tagged-stash.txt

## 2026-09-21

the Branch/Tag column now sizes to the pill each row actually draws, the highest-priority ref plus its +N badge, so a label that shared its row with a badge is no longer truncated by the badge's width

Changed goldens:

     M src/__tests__/goldens/graph-render/lane-01-behind-only.txt
     M src/__tests__/goldens/graph-render/lane-01-behind-only.wip.txt
     M src/__tests__/goldens/graph-render/lane-02-local-ahead-no-remote.txt
     M src/__tests__/goldens/graph-render/lane-03-detached-old.txt
     M src/__tests__/goldens/graph-render/lane-04-tiebreak-upstream-vs-topic.txt
     M src/__tests__/goldens/graph-render/lane-05-diverged.hidden.txt
     M src/__tests__/goldens/graph-render/lane-05-diverged.txt
     M src/__tests__/goldens/graph-render/lane-06-tag-only-chain.txt
     M src/__tests__/goldens/graph-render/lane-07-tag-on-unpulled.txt
     M src/__tests__/goldens/graph-render/lane-08-stash-on-tip-behind.txt
     M src/__tests__/goldens/graph-render/lane-09-branch-point-below-head.txt
     M src/__tests__/goldens/graph-render/lane-10-two-remotes.txt
     M src/__tests__/goldens/graph-render/lane-11-merge-in-head-chain.txt
     M src/__tests__/goldens/graph-render/lane-12-author-vs-committer.txt
     M src/__tests__/goldens/graph-render/lane-13-tall-linear.txt
     M src/__tests__/goldens/graph-render/merge-01-octopus-merge.txt
     M src/__tests__/goldens/graph-render/merge-02-criss-cross.txt
     M src/__tests__/goldens/graph-render/merge-03-merge-of-merges.txt
     M src/__tests__/goldens/graph-render/merge-04-three-topics.txt
     M src/__tests__/goldens/graph-render/merge-05-sequential-merges.txt
     M src/__tests__/goldens/graph-render/merge-06-merge-second-parent-newer.txt
     M src/__tests__/goldens/graph-render/merge-07-fork-sibling-older.txt
     M src/__tests__/goldens/graph-render/merge-08-fork-sibling-newer.txt
     M src/__tests__/goldens/graph-render/merge-09-column-saturation.txt
     M src/__tests__/goldens/graph-render/merge-10-merge-parent-left.txt
     M src/__tests__/goldens/graph-render/merge-11-fork-in-left.txt
     M src/__tests__/goldens/graph-render/merge-12-pagination-boundary.txt
     M src/__tests__/goldens/graph-render/merge-13-freed-column-left.txt
     M src/__tests__/goldens/graph-render/merge-14-spiral-right-before-left.txt
     M src/__tests__/goldens/graph-render/stash-01-clean-inline.txt
     M src/__tests__/goldens/graph-render/stash-02-dirty-tracked.txt
     M src/__tests__/goldens/graph-render/stash-02-dirty-tracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-03-dirty-untracked.txt
     M src/__tests__/goldens/graph-render/stash-03-dirty-untracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-04-dirty-staged.txt
     M src/__tests__/goldens/graph-render/stash-04-dirty-staged.wip.txt
     M src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.txt
     M src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.wip.txt
     M src/__tests__/goldens/graph-render/stash-06-ignored-stays-inline.txt
     M src/__tests__/goldens/graph-render/stash-07-multi-stash-clean.txt
     M src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.txt
     M src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.wip.txt
     M src/__tests__/goldens/graph-render/stash-09-topic-above-parent.txt
     M src/__tests__/goldens/graph-render/stash-10-topic-below-parent.txt
     M src/__tests__/goldens/graph-render/stash-11-stash-parent-mid-chain.txt
     M src/__tests__/goldens/graph-render/stash-12-orphan-stash.txt
     M src/__tests__/goldens/graph-render/stash-13-detached-head.txt
     M src/__tests__/goldens/graph-render/stash-14-merge-tip.txt
     M src/__tests__/goldens/graph-render/stash-14-merge-tip.wip.txt
     M src/__tests__/goldens/graph-render/stash-15-backdated-stash.txt
     M src/__tests__/goldens/graph-render/stash-16-bare-repo.git.txt
     M src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.txt
     M src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.wip.txt
     M src/__tests__/goldens/graph-render/stash-18-many-files.txt
     M src/__tests__/goldens/graph-render/stash-18-many-files.wip.txt
     M src/__tests__/goldens/graph-render/stash-19-two-backdated.txt
     M src/__tests__/goldens/graph-render/stash-20-stash-on-stash.txt
     M src/__tests__/goldens/graph-render/stash-21-tagged-stash.txt

## 2026-09-22

TRUNK-255: scope the graph's clip-path ids per mounted instance so one tab's collapsed column stops clipping another's rails; clip the dot layer so a collapsed column stops painting dots over the message text; fade the rails out under the hugged dots instead of cutting them at a hard line, hiding them entirely once the hug covers the band; clamp dots to lane centres; and inset every stroked marker by half its stroke so the merge ring, WIP circle and stash square measure the same 12px as a solid dot. Joao tested the rendered result in the app and directed the accept.

Changed goldens:

     M src/__tests__/goldens/graph-render/lane-01-behind-only.txt
     M src/__tests__/goldens/graph-render/lane-01-behind-only.wip.txt
     M src/__tests__/goldens/graph-render/lane-02-local-ahead-no-remote.txt
     M src/__tests__/goldens/graph-render/lane-03-detached-old.txt
     M src/__tests__/goldens/graph-render/lane-04-tiebreak-upstream-vs-topic.txt
     M src/__tests__/goldens/graph-render/lane-05-diverged.hidden.txt
     M src/__tests__/goldens/graph-render/lane-05-diverged.txt
     M src/__tests__/goldens/graph-render/lane-06-tag-only-chain.txt
     M src/__tests__/goldens/graph-render/lane-07-tag-on-unpulled.txt
     M src/__tests__/goldens/graph-render/lane-08-stash-on-tip-behind.txt
     M src/__tests__/goldens/graph-render/lane-09-branch-point-below-head.txt
     M src/__tests__/goldens/graph-render/lane-10-two-remotes.txt
     M src/__tests__/goldens/graph-render/lane-11-merge-in-head-chain.txt
     M src/__tests__/goldens/graph-render/lane-12-author-vs-committer.txt
     M src/__tests__/goldens/graph-render/lane-13-tall-linear.txt
     M src/__tests__/goldens/graph-render/merge-01-octopus-merge.txt
     M src/__tests__/goldens/graph-render/merge-02-criss-cross.txt
     M src/__tests__/goldens/graph-render/merge-03-merge-of-merges.txt
     M src/__tests__/goldens/graph-render/merge-04-three-topics.txt
     M src/__tests__/goldens/graph-render/merge-05-sequential-merges.txt
     M src/__tests__/goldens/graph-render/merge-06-merge-second-parent-newer.txt
     M src/__tests__/goldens/graph-render/merge-07-fork-sibling-older.txt
     M src/__tests__/goldens/graph-render/merge-08-fork-sibling-newer.txt
     M src/__tests__/goldens/graph-render/merge-09-column-saturation.txt
     M src/__tests__/goldens/graph-render/merge-10-merge-parent-left.txt
     M src/__tests__/goldens/graph-render/merge-11-fork-in-left.txt
     M src/__tests__/goldens/graph-render/merge-12-pagination-boundary.txt
     M src/__tests__/goldens/graph-render/merge-13-freed-column-left.txt
     M src/__tests__/goldens/graph-render/merge-14-spiral-right-before-left.txt
     M src/__tests__/goldens/graph-render/stash-01-clean-inline.txt
     M src/__tests__/goldens/graph-render/stash-02-dirty-tracked.txt
     M src/__tests__/goldens/graph-render/stash-02-dirty-tracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-03-dirty-untracked.txt
     M src/__tests__/goldens/graph-render/stash-03-dirty-untracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-04-dirty-staged.txt
     M src/__tests__/goldens/graph-render/stash-04-dirty-staged.wip.txt
     M src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.txt
     M src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.wip.txt
     M src/__tests__/goldens/graph-render/stash-06-ignored-stays-inline.txt
     M src/__tests__/goldens/graph-render/stash-07-multi-stash-clean.txt
     M src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.txt
     M src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.wip.txt
     M src/__tests__/goldens/graph-render/stash-09-topic-above-parent.txt
     M src/__tests__/goldens/graph-render/stash-10-topic-below-parent.txt
     M src/__tests__/goldens/graph-render/stash-11-stash-parent-mid-chain.txt
     M src/__tests__/goldens/graph-render/stash-12-orphan-stash.txt
     M src/__tests__/goldens/graph-render/stash-13-detached-head.txt
     M src/__tests__/goldens/graph-render/stash-14-merge-tip.txt
     M src/__tests__/goldens/graph-render/stash-14-merge-tip.wip.txt
     M src/__tests__/goldens/graph-render/stash-15-backdated-stash.txt
     M src/__tests__/goldens/graph-render/stash-16-bare-repo.git.txt
     M src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.txt
     M src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.wip.txt
     M src/__tests__/goldens/graph-render/stash-18-many-files.txt
     M src/__tests__/goldens/graph-render/stash-18-many-files.wip.txt
     M src/__tests__/goldens/graph-render/stash-19-two-backdated.txt
     M src/__tests__/goldens/graph-render/stash-20-stash-on-stash.txt
     M src/__tests__/goldens/graph-render/stash-21-tagged-stash.txt

## 2026-09-22

each ref pill is clipped to the Branch/Tag column so nothing it draws paints over the lanes, and the +N badge is reserved at the 26px it is drawn rather than 20px, so lane-10's label reads origin/… where it read origin/m…

Changed goldens:

     M src/__tests__/goldens/graph-render/lane-01-behind-only.txt
     M src/__tests__/goldens/graph-render/lane-01-behind-only.wip.txt
     M src/__tests__/goldens/graph-render/lane-02-local-ahead-no-remote.txt
     M src/__tests__/goldens/graph-render/lane-03-detached-old.txt
     M src/__tests__/goldens/graph-render/lane-04-tiebreak-upstream-vs-topic.txt
     M src/__tests__/goldens/graph-render/lane-05-diverged.hidden.txt
     M src/__tests__/goldens/graph-render/lane-05-diverged.txt
     M src/__tests__/goldens/graph-render/lane-06-tag-only-chain.txt
     M src/__tests__/goldens/graph-render/lane-07-tag-on-unpulled.txt
     M src/__tests__/goldens/graph-render/lane-08-stash-on-tip-behind.txt
     M src/__tests__/goldens/graph-render/lane-09-branch-point-below-head.txt
     M src/__tests__/goldens/graph-render/lane-10-two-remotes.txt
     M src/__tests__/goldens/graph-render/lane-11-merge-in-head-chain.txt
     M src/__tests__/goldens/graph-render/lane-12-author-vs-committer.txt
     M src/__tests__/goldens/graph-render/lane-13-tall-linear.txt
     M src/__tests__/goldens/graph-render/merge-01-octopus-merge.txt
     M src/__tests__/goldens/graph-render/merge-02-criss-cross.txt
     M src/__tests__/goldens/graph-render/merge-03-merge-of-merges.txt
     M src/__tests__/goldens/graph-render/merge-04-three-topics.txt
     M src/__tests__/goldens/graph-render/merge-05-sequential-merges.txt
     M src/__tests__/goldens/graph-render/merge-06-merge-second-parent-newer.txt
     M src/__tests__/goldens/graph-render/merge-07-fork-sibling-older.txt
     M src/__tests__/goldens/graph-render/merge-08-fork-sibling-newer.txt
     M src/__tests__/goldens/graph-render/merge-09-column-saturation.txt
     M src/__tests__/goldens/graph-render/merge-10-merge-parent-left.txt
     M src/__tests__/goldens/graph-render/merge-11-fork-in-left.txt
     M src/__tests__/goldens/graph-render/merge-12-pagination-boundary.txt
     M src/__tests__/goldens/graph-render/merge-13-freed-column-left.txt
     M src/__tests__/goldens/graph-render/merge-14-spiral-right-before-left.txt
     M src/__tests__/goldens/graph-render/stash-01-clean-inline.txt
     M src/__tests__/goldens/graph-render/stash-02-dirty-tracked.txt
     M src/__tests__/goldens/graph-render/stash-02-dirty-tracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-03-dirty-untracked.txt
     M src/__tests__/goldens/graph-render/stash-03-dirty-untracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-04-dirty-staged.txt
     M src/__tests__/goldens/graph-render/stash-04-dirty-staged.wip.txt
     M src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.txt
     M src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.wip.txt
     M src/__tests__/goldens/graph-render/stash-06-ignored-stays-inline.txt
     M src/__tests__/goldens/graph-render/stash-07-multi-stash-clean.txt
     M src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.txt
     M src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.wip.txt
     M src/__tests__/goldens/graph-render/stash-09-topic-above-parent.txt
     M src/__tests__/goldens/graph-render/stash-10-topic-below-parent.txt
     M src/__tests__/goldens/graph-render/stash-11-stash-parent-mid-chain.txt
     M src/__tests__/goldens/graph-render/stash-12-orphan-stash.txt
     M src/__tests__/goldens/graph-render/stash-13-detached-head.txt
     M src/__tests__/goldens/graph-render/stash-14-merge-tip.txt
     M src/__tests__/goldens/graph-render/stash-14-merge-tip.wip.txt
     M src/__tests__/goldens/graph-render/stash-15-backdated-stash.txt
     M src/__tests__/goldens/graph-render/stash-16-bare-repo.git.txt
     M src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.txt
     M src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.wip.txt
     M src/__tests__/goldens/graph-render/stash-18-many-files.txt
     M src/__tests__/goldens/graph-render/stash-18-many-files.wip.txt
     M src/__tests__/goldens/graph-render/stash-19-two-backdated.txt
     M src/__tests__/goldens/graph-render/stash-20-stash-on-stash.txt
     M src/__tests__/goldens/graph-render/stash-21-tagged-stash.txt

## 2026-09-22

restoring stored widths no longer overwrites the fits, so the graph column keeps its lane fit instead of the 24px default and 39 goldens stop drawing rail fades that said the lanes ran past the column

Changed goldens:

     M src/__tests__/goldens/graph-render/lane-04-tiebreak-upstream-vs-topic.txt
     M src/__tests__/goldens/graph-render/lane-05-diverged.txt
     M src/__tests__/goldens/graph-render/lane-08-stash-on-tip-behind.txt
     M src/__tests__/goldens/graph-render/lane-09-branch-point-below-head.txt
     M src/__tests__/goldens/graph-render/lane-11-merge-in-head-chain.txt
     M src/__tests__/goldens/graph-render/lane-12-author-vs-committer.txt
     M src/__tests__/goldens/graph-render/merge-01-octopus-merge.txt
     M src/__tests__/goldens/graph-render/merge-02-criss-cross.txt
     M src/__tests__/goldens/graph-render/merge-03-merge-of-merges.txt
     M src/__tests__/goldens/graph-render/merge-04-three-topics.txt
     M src/__tests__/goldens/graph-render/merge-05-sequential-merges.txt
     M src/__tests__/goldens/graph-render/merge-06-merge-second-parent-newer.txt
     M src/__tests__/goldens/graph-render/merge-07-fork-sibling-older.txt
     M src/__tests__/goldens/graph-render/merge-08-fork-sibling-newer.txt
     M src/__tests__/goldens/graph-render/merge-09-column-saturation.txt
     M src/__tests__/goldens/graph-render/merge-10-merge-parent-left.txt
     M src/__tests__/goldens/graph-render/merge-11-fork-in-left.txt
     M src/__tests__/goldens/graph-render/merge-12-pagination-boundary.txt
     M src/__tests__/goldens/graph-render/merge-13-freed-column-left.txt
     M src/__tests__/goldens/graph-render/merge-14-spiral-right-before-left.txt
     M src/__tests__/goldens/graph-render/stash-02-dirty-tracked.txt
     M src/__tests__/goldens/graph-render/stash-02-dirty-tracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-03-dirty-untracked.txt
     M src/__tests__/goldens/graph-render/stash-03-dirty-untracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-04-dirty-staged.txt
     M src/__tests__/goldens/graph-render/stash-04-dirty-staged.wip.txt
     M src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.txt
     M src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.wip.txt
     M src/__tests__/goldens/graph-render/stash-07-multi-stash-clean.txt
     M src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.txt
     M src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.wip.txt
     M src/__tests__/goldens/graph-render/stash-09-topic-above-parent.txt
     M src/__tests__/goldens/graph-render/stash-10-topic-below-parent.txt
     M src/__tests__/goldens/graph-render/stash-11-stash-parent-mid-chain.txt
     M src/__tests__/goldens/graph-render/stash-14-merge-tip.txt
     M src/__tests__/goldens/graph-render/stash-14-merge-tip.wip.txt
     M src/__tests__/goldens/graph-render/stash-18-many-files.txt
     M src/__tests__/goldens/graph-render/stash-18-many-files.wip.txt
     M src/__tests__/goldens/graph-render/stash-19-two-backdated.txt

## 2026-09-22

the Branch/Tag column fits the widest pill its page shows instead of a fixed 120px, so every lane offset leaves 124: 57 narrower, and lane-10 wider at 138 with origin/main whole beside its badge

Changed goldens:

     M src/__tests__/goldens/graph-render/lane-01-behind-only.txt
     M src/__tests__/goldens/graph-render/lane-01-behind-only.wip.txt
     M src/__tests__/goldens/graph-render/lane-02-local-ahead-no-remote.txt
     M src/__tests__/goldens/graph-render/lane-03-detached-old.txt
     M src/__tests__/goldens/graph-render/lane-04-tiebreak-upstream-vs-topic.txt
     M src/__tests__/goldens/graph-render/lane-05-diverged.hidden.txt
     M src/__tests__/goldens/graph-render/lane-05-diverged.txt
     M src/__tests__/goldens/graph-render/lane-06-tag-only-chain.txt
     M src/__tests__/goldens/graph-render/lane-07-tag-on-unpulled.txt
     M src/__tests__/goldens/graph-render/lane-08-stash-on-tip-behind.txt
     M src/__tests__/goldens/graph-render/lane-09-branch-point-below-head.txt
     M src/__tests__/goldens/graph-render/lane-10-two-remotes.txt
     M src/__tests__/goldens/graph-render/lane-11-merge-in-head-chain.txt
     M src/__tests__/goldens/graph-render/lane-12-author-vs-committer.txt
     M src/__tests__/goldens/graph-render/lane-13-tall-linear.txt
     M src/__tests__/goldens/graph-render/merge-01-octopus-merge.txt
     M src/__tests__/goldens/graph-render/merge-02-criss-cross.txt
     M src/__tests__/goldens/graph-render/merge-03-merge-of-merges.txt
     M src/__tests__/goldens/graph-render/merge-04-three-topics.txt
     M src/__tests__/goldens/graph-render/merge-05-sequential-merges.txt
     M src/__tests__/goldens/graph-render/merge-06-merge-second-parent-newer.txt
     M src/__tests__/goldens/graph-render/merge-07-fork-sibling-older.txt
     M src/__tests__/goldens/graph-render/merge-08-fork-sibling-newer.txt
     M src/__tests__/goldens/graph-render/merge-09-column-saturation.txt
     M src/__tests__/goldens/graph-render/merge-10-merge-parent-left.txt
     M src/__tests__/goldens/graph-render/merge-11-fork-in-left.txt
     M src/__tests__/goldens/graph-render/merge-12-pagination-boundary.txt
     M src/__tests__/goldens/graph-render/merge-13-freed-column-left.txt
     M src/__tests__/goldens/graph-render/merge-14-spiral-right-before-left.txt
     M src/__tests__/goldens/graph-render/stash-01-clean-inline.txt
     M src/__tests__/goldens/graph-render/stash-02-dirty-tracked.txt
     M src/__tests__/goldens/graph-render/stash-02-dirty-tracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-03-dirty-untracked.txt
     M src/__tests__/goldens/graph-render/stash-03-dirty-untracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-04-dirty-staged.txt
     M src/__tests__/goldens/graph-render/stash-04-dirty-staged.wip.txt
     M src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.txt
     M src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.wip.txt
     M src/__tests__/goldens/graph-render/stash-06-ignored-stays-inline.txt
     M src/__tests__/goldens/graph-render/stash-07-multi-stash-clean.txt
     M src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.txt
     M src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.wip.txt
     M src/__tests__/goldens/graph-render/stash-09-topic-above-parent.txt
     M src/__tests__/goldens/graph-render/stash-10-topic-below-parent.txt
     M src/__tests__/goldens/graph-render/stash-11-stash-parent-mid-chain.txt
     M src/__tests__/goldens/graph-render/stash-12-orphan-stash.txt
     M src/__tests__/goldens/graph-render/stash-13-detached-head.txt
     M src/__tests__/goldens/graph-render/stash-14-merge-tip.txt
     M src/__tests__/goldens/graph-render/stash-14-merge-tip.wip.txt
     M src/__tests__/goldens/graph-render/stash-15-backdated-stash.txt
     M src/__tests__/goldens/graph-render/stash-16-bare-repo.git.txt
     M src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.txt
     M src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.wip.txt
     M src/__tests__/goldens/graph-render/stash-18-many-files.txt
     M src/__tests__/goldens/graph-render/stash-18-many-files.wip.txt
     M src/__tests__/goldens/graph-render/stash-19-two-backdated.txt
     M src/__tests__/goldens/graph-render/stash-20-stash-on-stash.txt
     M src/__tests__/goldens/graph-render/stash-21-tagged-stash.txt

## 2026-09-22

Branch/Tag's fit now stops at the column's floor, HEAD's main pill whole (owner's direction 2026-09-23); lane-02's new and old pills fitted 56px, so its lanes start 6px later

Changed goldens:

     M src/__tests__/goldens/graph-render/lane-02-local-ahead-no-remote.txt

## 2026-09-27

TRUNK-293: WIP ring drawn as one arc per dash, so no platform dasher places the dashes

Changed goldens:

     M src/__tests__/goldens/graph-render/lane-01-behind-only.wip.txt
     M src/__tests__/goldens/graph-render/stash-02-dirty-tracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-03-dirty-untracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-04-dirty-staged.wip.txt
     M src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.wip.txt
     M src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.wip.txt
     M src/__tests__/goldens/graph-render/stash-14-merge-tip.wip.txt
     M src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.wip.txt
     M src/__tests__/goldens/graph-render/stash-18-many-files.wip.txt

## 2026-09-27

TRUNK-291: every stash stops its rails at the square's edge, so a stash with a stash on top shows no rail inside it

Changed goldens:

     M src/__tests__/goldens/graph-render/stash-20-stash-on-stash.txt

## 2026-09-28

WIP ring: fit a whole number of dash periods round the ring. At the app's radius the ring is 5.5 periods of 3px dash and 3px gap, so the last dash was cut short and run on into the first, leaving one 6px dash where every other is 3px. Each dash and gap is now stretched alike (3.3px at radius 5.25) so none touch. Only the WIP marker's path changes.

Changed goldens:

     M src/__tests__/goldens/graph-render/lane-01-behind-only.wip.txt
     M src/__tests__/goldens/graph-render/stash-02-dirty-tracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-03-dirty-untracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-04-dirty-staged.wip.txt
     M src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.wip.txt
     M src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.wip.txt
     M src/__tests__/goldens/graph-render/stash-14-merge-tip.wip.txt
     M src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.wip.txt
     M src/__tests__/goldens/graph-render/stash-18-many-files.wip.txt

## 2026-10-03

inline styles moved to utilities and style: directives; attribute shape only, no pixel moves

Changed goldens:

     M src/__tests__/goldens/graph-render/lane-01-behind-only.txt
     M src/__tests__/goldens/graph-render/lane-01-behind-only.wip.txt
     M src/__tests__/goldens/graph-render/lane-02-local-ahead-no-remote.txt
     M src/__tests__/goldens/graph-render/lane-03-detached-old.txt
     M src/__tests__/goldens/graph-render/lane-04-tiebreak-upstream-vs-topic.txt
     M src/__tests__/goldens/graph-render/lane-05-diverged.hidden.txt
     M src/__tests__/goldens/graph-render/lane-05-diverged.txt
     M src/__tests__/goldens/graph-render/lane-06-tag-only-chain.txt
     M src/__tests__/goldens/graph-render/lane-07-tag-on-unpulled.txt
     M src/__tests__/goldens/graph-render/lane-08-stash-on-tip-behind.txt
     M src/__tests__/goldens/graph-render/lane-09-branch-point-below-head.txt
     M src/__tests__/goldens/graph-render/lane-10-two-remotes.txt
     M src/__tests__/goldens/graph-render/lane-11-merge-in-head-chain.txt
     M src/__tests__/goldens/graph-render/lane-12-author-vs-committer.txt
     M src/__tests__/goldens/graph-render/lane-13-tall-linear.txt
     M src/__tests__/goldens/graph-render/merge-01-octopus-merge.txt
     M src/__tests__/goldens/graph-render/merge-02-criss-cross.txt
     M src/__tests__/goldens/graph-render/merge-03-merge-of-merges.txt
     M src/__tests__/goldens/graph-render/merge-04-three-topics.txt
     M src/__tests__/goldens/graph-render/merge-05-sequential-merges.txt
     M src/__tests__/goldens/graph-render/merge-06-merge-second-parent-newer.txt
     M src/__tests__/goldens/graph-render/merge-07-fork-sibling-older.txt
     M src/__tests__/goldens/graph-render/merge-08-fork-sibling-newer.txt
     M src/__tests__/goldens/graph-render/merge-09-column-saturation.txt
     M src/__tests__/goldens/graph-render/merge-10-merge-parent-left.txt
     M src/__tests__/goldens/graph-render/merge-11-fork-in-left.txt
     M src/__tests__/goldens/graph-render/merge-12-pagination-boundary.txt
     M src/__tests__/goldens/graph-render/merge-13-freed-column-left.txt
     M src/__tests__/goldens/graph-render/merge-14-spiral-right-before-left.txt
     M src/__tests__/goldens/graph-render/stash-01-clean-inline.txt
     M src/__tests__/goldens/graph-render/stash-02-dirty-tracked.txt
     M src/__tests__/goldens/graph-render/stash-02-dirty-tracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-03-dirty-untracked.txt
     M src/__tests__/goldens/graph-render/stash-03-dirty-untracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-04-dirty-staged.txt
     M src/__tests__/goldens/graph-render/stash-04-dirty-staged.wip.txt
     M src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.txt
     M src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.wip.txt
     M src/__tests__/goldens/graph-render/stash-06-ignored-stays-inline.txt
     M src/__tests__/goldens/graph-render/stash-07-multi-stash-clean.txt
     M src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.txt
     M src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.wip.txt
     M src/__tests__/goldens/graph-render/stash-09-topic-above-parent.txt
     M src/__tests__/goldens/graph-render/stash-10-topic-below-parent.txt
     M src/__tests__/goldens/graph-render/stash-11-stash-parent-mid-chain.txt
     M src/__tests__/goldens/graph-render/stash-12-orphan-stash.txt
     M src/__tests__/goldens/graph-render/stash-13-detached-head.txt
     M src/__tests__/goldens/graph-render/stash-14-merge-tip.txt
     M src/__tests__/goldens/graph-render/stash-14-merge-tip.wip.txt
     M src/__tests__/goldens/graph-render/stash-15-backdated-stash.txt
     M src/__tests__/goldens/graph-render/stash-16-bare-repo.git.txt
     M src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.txt
     M src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.wip.txt
     M src/__tests__/goldens/graph-render/stash-18-many-files.txt
     M src/__tests__/goldens/graph-render/stash-18-many-files.wip.txt
     M src/__tests__/goldens/graph-render/stash-19-two-backdated.txt
     M src/__tests__/goldens/graph-render/stash-20-stash-on-stash.txt
     M src/__tests__/goldens/graph-render/stash-21-tagged-stash.txt

## 2026-10-05

TRUNK-307: ref pills and the overflow badge take the pointer through HitArea buttons; the overlay svg is presentational

Changed goldens:

     M src/__tests__/goldens/graph-render/lane-01-behind-only.txt
     M src/__tests__/goldens/graph-render/lane-01-behind-only.wip.txt
     M src/__tests__/goldens/graph-render/lane-02-local-ahead-no-remote.txt
     M src/__tests__/goldens/graph-render/lane-03-detached-old.txt
     M src/__tests__/goldens/graph-render/lane-04-tiebreak-upstream-vs-topic.txt
     M src/__tests__/goldens/graph-render/lane-05-diverged.hidden.txt
     M src/__tests__/goldens/graph-render/lane-05-diverged.txt
     M src/__tests__/goldens/graph-render/lane-06-tag-only-chain.txt
     M src/__tests__/goldens/graph-render/lane-07-tag-on-unpulled.txt
     M src/__tests__/goldens/graph-render/lane-08-stash-on-tip-behind.txt
     M src/__tests__/goldens/graph-render/lane-09-branch-point-below-head.txt
     M src/__tests__/goldens/graph-render/lane-10-two-remotes.txt
     M src/__tests__/goldens/graph-render/lane-11-merge-in-head-chain.txt
     M src/__tests__/goldens/graph-render/lane-12-author-vs-committer.txt
     M src/__tests__/goldens/graph-render/lane-13-tall-linear.txt
     M src/__tests__/goldens/graph-render/merge-01-octopus-merge.txt
     M src/__tests__/goldens/graph-render/merge-02-criss-cross.txt
     M src/__tests__/goldens/graph-render/merge-03-merge-of-merges.txt
     M src/__tests__/goldens/graph-render/merge-04-three-topics.txt
     M src/__tests__/goldens/graph-render/merge-05-sequential-merges.txt
     M src/__tests__/goldens/graph-render/merge-06-merge-second-parent-newer.txt
     M src/__tests__/goldens/graph-render/merge-07-fork-sibling-older.txt
     M src/__tests__/goldens/graph-render/merge-08-fork-sibling-newer.txt
     M src/__tests__/goldens/graph-render/merge-09-column-saturation.txt
     M src/__tests__/goldens/graph-render/merge-10-merge-parent-left.txt
     M src/__tests__/goldens/graph-render/merge-11-fork-in-left.txt
     M src/__tests__/goldens/graph-render/merge-12-pagination-boundary.txt
     M src/__tests__/goldens/graph-render/merge-13-freed-column-left.txt
     M src/__tests__/goldens/graph-render/merge-14-spiral-right-before-left.txt
     M src/__tests__/goldens/graph-render/stash-01-clean-inline.txt
     M src/__tests__/goldens/graph-render/stash-02-dirty-tracked.txt
     M src/__tests__/goldens/graph-render/stash-02-dirty-tracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-03-dirty-untracked.txt
     M src/__tests__/goldens/graph-render/stash-03-dirty-untracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-04-dirty-staged.txt
     M src/__tests__/goldens/graph-render/stash-04-dirty-staged.wip.txt
     M src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.txt
     M src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.wip.txt
     M src/__tests__/goldens/graph-render/stash-06-ignored-stays-inline.txt
     M src/__tests__/goldens/graph-render/stash-07-multi-stash-clean.txt
     M src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.txt
     M src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.wip.txt
     M src/__tests__/goldens/graph-render/stash-09-topic-above-parent.txt
     M src/__tests__/goldens/graph-render/stash-10-topic-below-parent.txt
     M src/__tests__/goldens/graph-render/stash-11-stash-parent-mid-chain.txt
     M src/__tests__/goldens/graph-render/stash-12-orphan-stash.txt
     M src/__tests__/goldens/graph-render/stash-13-detached-head.txt
     M src/__tests__/goldens/graph-render/stash-14-merge-tip.txt
     M src/__tests__/goldens/graph-render/stash-14-merge-tip.wip.txt
     M src/__tests__/goldens/graph-render/stash-15-backdated-stash.txt
     M src/__tests__/goldens/graph-render/stash-16-bare-repo.git.txt
     M src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.txt
     M src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.wip.txt
     M src/__tests__/goldens/graph-render/stash-18-many-files.txt
     M src/__tests__/goldens/graph-render/stash-18-many-files.wip.txt
     M src/__tests__/goldens/graph-render/stash-19-two-backdated.txt
     M src/__tests__/goldens/graph-render/stash-20-stash-on-stash.txt
     M src/__tests__/goldens/graph-render/stash-21-tagged-stash.txt

## 2026-10-15

update Lucide to 1.57.0: its icon renderer emits the same CSS class tokens in a different order, leaving graph geometry and appearance unchanged

Changed goldens:

     M src/__tests__/goldens/graph-render/lane-01-behind-only.txt
     M src/__tests__/goldens/graph-render/lane-01-behind-only.wip.txt
     M src/__tests__/goldens/graph-render/lane-02-local-ahead-no-remote.txt
     M src/__tests__/goldens/graph-render/lane-03-detached-old.txt
     M src/__tests__/goldens/graph-render/lane-04-tiebreak-upstream-vs-topic.txt
     M src/__tests__/goldens/graph-render/lane-05-diverged.hidden.txt
     M src/__tests__/goldens/graph-render/lane-05-diverged.txt
     M src/__tests__/goldens/graph-render/lane-06-tag-only-chain.txt
     M src/__tests__/goldens/graph-render/lane-07-tag-on-unpulled.txt
     M src/__tests__/goldens/graph-render/lane-08-stash-on-tip-behind.txt
     M src/__tests__/goldens/graph-render/lane-09-branch-point-below-head.txt
     M src/__tests__/goldens/graph-render/lane-10-two-remotes.txt
     M src/__tests__/goldens/graph-render/lane-11-merge-in-head-chain.txt
     M src/__tests__/goldens/graph-render/lane-12-author-vs-committer.txt
     M src/__tests__/goldens/graph-render/lane-13-tall-linear.txt
     M src/__tests__/goldens/graph-render/merge-01-octopus-merge.txt
     M src/__tests__/goldens/graph-render/merge-02-criss-cross.txt
     M src/__tests__/goldens/graph-render/merge-03-merge-of-merges.txt
     M src/__tests__/goldens/graph-render/merge-04-three-topics.txt
     M src/__tests__/goldens/graph-render/merge-05-sequential-merges.txt
     M src/__tests__/goldens/graph-render/merge-06-merge-second-parent-newer.txt
     M src/__tests__/goldens/graph-render/merge-07-fork-sibling-older.txt
     M src/__tests__/goldens/graph-render/merge-08-fork-sibling-newer.txt
     M src/__tests__/goldens/graph-render/merge-09-column-saturation.txt
     M src/__tests__/goldens/graph-render/merge-10-merge-parent-left.txt
     M src/__tests__/goldens/graph-render/merge-11-fork-in-left.txt
     M src/__tests__/goldens/graph-render/merge-12-pagination-boundary.txt
     M src/__tests__/goldens/graph-render/merge-13-freed-column-left.txt
     M src/__tests__/goldens/graph-render/merge-14-spiral-right-before-left.txt
     M src/__tests__/goldens/graph-render/stash-01-clean-inline.txt
     M src/__tests__/goldens/graph-render/stash-02-dirty-tracked.txt
     M src/__tests__/goldens/graph-render/stash-02-dirty-tracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-03-dirty-untracked.txt
     M src/__tests__/goldens/graph-render/stash-03-dirty-untracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-04-dirty-staged.txt
     M src/__tests__/goldens/graph-render/stash-04-dirty-staged.wip.txt
     M src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.txt
     M src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.wip.txt
     M src/__tests__/goldens/graph-render/stash-06-ignored-stays-inline.txt
     M src/__tests__/goldens/graph-render/stash-07-multi-stash-clean.txt
     M src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.txt
     M src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.wip.txt
     M src/__tests__/goldens/graph-render/stash-09-topic-above-parent.txt
     M src/__tests__/goldens/graph-render/stash-10-topic-below-parent.txt
     M src/__tests__/goldens/graph-render/stash-11-stash-parent-mid-chain.txt
     M src/__tests__/goldens/graph-render/stash-12-orphan-stash.txt
     M src/__tests__/goldens/graph-render/stash-13-detached-head.txt
     M src/__tests__/goldens/graph-render/stash-14-merge-tip.txt
     M src/__tests__/goldens/graph-render/stash-14-merge-tip.wip.txt
     M src/__tests__/goldens/graph-render/stash-15-backdated-stash.txt
     M src/__tests__/goldens/graph-render/stash-16-bare-repo.git.txt
     M src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.txt
     M src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.wip.txt
     M src/__tests__/goldens/graph-render/stash-18-many-files.txt
     M src/__tests__/goldens/graph-render/stash-18-many-files.wip.txt
     M src/__tests__/goldens/graph-render/stash-19-two-backdated.txt
     M src/__tests__/goldens/graph-render/stash-20-stash-on-stash.txt
     M src/__tests__/goldens/graph-render/stash-21-tagged-stash.txt

## 2026-11-10

Every column of the commit list keeps one 8px inset in its header and rows, and ref pills start at that inset, so the lanes and pills move right to sit under their header labels (approved by the user)

Changed goldens:

     M src/__tests__/goldens/graph-render/lane-01-behind-only.txt
     M src/__tests__/goldens/graph-render/lane-01-behind-only.wip.txt
     M src/__tests__/goldens/graph-render/lane-02-local-ahead-no-remote.txt
     M src/__tests__/goldens/graph-render/lane-03-detached-old.txt
     M src/__tests__/goldens/graph-render/lane-04-tiebreak-upstream-vs-topic.txt
     M src/__tests__/goldens/graph-render/lane-05-diverged.hidden.txt
     M src/__tests__/goldens/graph-render/lane-05-diverged.txt
     M src/__tests__/goldens/graph-render/lane-06-tag-only-chain.txt
     M src/__tests__/goldens/graph-render/lane-07-tag-on-unpulled.txt
     M src/__tests__/goldens/graph-render/lane-08-stash-on-tip-behind.txt
     M src/__tests__/goldens/graph-render/lane-09-branch-point-below-head.txt
     M src/__tests__/goldens/graph-render/lane-10-two-remotes.txt
     M src/__tests__/goldens/graph-render/lane-11-merge-in-head-chain.txt
     M src/__tests__/goldens/graph-render/lane-12-author-vs-committer.txt
     M src/__tests__/goldens/graph-render/lane-13-tall-linear.txt
     M src/__tests__/goldens/graph-render/merge-01-octopus-merge.txt
     M src/__tests__/goldens/graph-render/merge-02-criss-cross.txt
     M src/__tests__/goldens/graph-render/merge-03-merge-of-merges.txt
     M src/__tests__/goldens/graph-render/merge-04-three-topics.txt
     M src/__tests__/goldens/graph-render/merge-05-sequential-merges.txt
     M src/__tests__/goldens/graph-render/merge-06-merge-second-parent-newer.txt
     M src/__tests__/goldens/graph-render/merge-07-fork-sibling-older.txt
     M src/__tests__/goldens/graph-render/merge-08-fork-sibling-newer.txt
     M src/__tests__/goldens/graph-render/merge-09-column-saturation.txt
     M src/__tests__/goldens/graph-render/merge-10-merge-parent-left.txt
     M src/__tests__/goldens/graph-render/merge-11-fork-in-left.txt
     M src/__tests__/goldens/graph-render/merge-12-pagination-boundary.txt
     M src/__tests__/goldens/graph-render/merge-13-freed-column-left.txt
     M src/__tests__/goldens/graph-render/merge-14-spiral-right-before-left.txt
     M src/__tests__/goldens/graph-render/stash-01-clean-inline.txt
     M src/__tests__/goldens/graph-render/stash-02-dirty-tracked.txt
     M src/__tests__/goldens/graph-render/stash-02-dirty-tracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-03-dirty-untracked.txt
     M src/__tests__/goldens/graph-render/stash-03-dirty-untracked.wip.txt
     M src/__tests__/goldens/graph-render/stash-04-dirty-staged.txt
     M src/__tests__/goldens/graph-render/stash-04-dirty-staged.wip.txt
     M src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.txt
     M src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.wip.txt
     M src/__tests__/goldens/graph-render/stash-06-ignored-stays-inline.txt
     M src/__tests__/goldens/graph-render/stash-07-multi-stash-clean.txt
     M src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.txt
     M src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.wip.txt
     M src/__tests__/goldens/graph-render/stash-09-topic-above-parent.txt
     M src/__tests__/goldens/graph-render/stash-10-topic-below-parent.txt
     M src/__tests__/goldens/graph-render/stash-11-stash-parent-mid-chain.txt
     M src/__tests__/goldens/graph-render/stash-12-orphan-stash.txt
     M src/__tests__/goldens/graph-render/stash-13-detached-head.txt
     M src/__tests__/goldens/graph-render/stash-14-merge-tip.txt
     M src/__tests__/goldens/graph-render/stash-14-merge-tip.wip.txt
     M src/__tests__/goldens/graph-render/stash-15-backdated-stash.txt
     M src/__tests__/goldens/graph-render/stash-16-bare-repo.git.txt
     M src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.txt
     M src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.wip.txt
     M src/__tests__/goldens/graph-render/stash-18-many-files.txt
     M src/__tests__/goldens/graph-render/stash-18-many-files.wip.txt
     M src/__tests__/goldens/graph-render/stash-19-two-backdated.txt
     M src/__tests__/goldens/graph-render/stash-20-stash-on-stash.txt
     M src/__tests__/goldens/graph-render/stash-21-tagged-stash.txt

## 2026-12-27

The label of the checked-out branch is drawn at weight 600, the heaviest the type scale has, where it was 700. Its size and weight come from classes, so the markup holds them there.

Changed goldens:

    src/__tests__/goldens/graph-render/lane-01-behind-only.txt
    src/__tests__/goldens/graph-render/lane-01-behind-only.wip.txt
    src/__tests__/goldens/graph-render/lane-02-local-ahead-no-remote.txt
    src/__tests__/goldens/graph-render/lane-03-detached-old.txt
    src/__tests__/goldens/graph-render/lane-04-tiebreak-upstream-vs-topic.txt
    src/__tests__/goldens/graph-render/lane-05-diverged.hidden.txt
    src/__tests__/goldens/graph-render/lane-05-diverged.txt
    src/__tests__/goldens/graph-render/lane-06-tag-only-chain.txt
    src/__tests__/goldens/graph-render/lane-07-tag-on-unpulled.txt
    src/__tests__/goldens/graph-render/lane-08-stash-on-tip-behind.txt
    src/__tests__/goldens/graph-render/lane-09-branch-point-below-head.txt
    src/__tests__/goldens/graph-render/lane-10-two-remotes.txt
    src/__tests__/goldens/graph-render/lane-11-merge-in-head-chain.txt
    src/__tests__/goldens/graph-render/lane-12-author-vs-committer.txt
    src/__tests__/goldens/graph-render/lane-13-tall-linear.txt
    src/__tests__/goldens/graph-render/merge-01-octopus-merge.txt
    src/__tests__/goldens/graph-render/merge-02-criss-cross.txt
    src/__tests__/goldens/graph-render/merge-03-merge-of-merges.txt
    src/__tests__/goldens/graph-render/merge-04-three-topics.txt
    src/__tests__/goldens/graph-render/merge-05-sequential-merges.txt
    src/__tests__/goldens/graph-render/merge-06-merge-second-parent-newer.txt
    src/__tests__/goldens/graph-render/merge-07-fork-sibling-older.txt
    src/__tests__/goldens/graph-render/merge-08-fork-sibling-newer.txt
    src/__tests__/goldens/graph-render/merge-09-column-saturation.txt
    src/__tests__/goldens/graph-render/merge-10-merge-parent-left.txt
    src/__tests__/goldens/graph-render/merge-11-fork-in-left.txt
    src/__tests__/goldens/graph-render/merge-12-pagination-boundary.txt
    src/__tests__/goldens/graph-render/merge-13-freed-column-left.txt
    src/__tests__/goldens/graph-render/merge-14-spiral-right-before-left.txt
    src/__tests__/goldens/graph-render/stash-01-clean-inline.txt
    src/__tests__/goldens/graph-render/stash-02-dirty-tracked.txt
    src/__tests__/goldens/graph-render/stash-02-dirty-tracked.wip.txt
    src/__tests__/goldens/graph-render/stash-03-dirty-untracked.txt
    src/__tests__/goldens/graph-render/stash-03-dirty-untracked.wip.txt
    src/__tests__/goldens/graph-render/stash-04-dirty-staged.txt
    src/__tests__/goldens/graph-render/stash-04-dirty-staged.wip.txt
    src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.txt
    src/__tests__/goldens/graph-render/stash-05-dirty-conflicted.wip.txt
    src/__tests__/goldens/graph-render/stash-06-ignored-stays-inline.txt
    src/__tests__/goldens/graph-render/stash-07-multi-stash-clean.txt
    src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.txt
    src/__tests__/goldens/graph-render/stash-08-multi-stash-dirty.wip.txt
    src/__tests__/goldens/graph-render/stash-09-topic-above-parent.txt
    src/__tests__/goldens/graph-render/stash-10-topic-below-parent.txt
    src/__tests__/goldens/graph-render/stash-11-stash-parent-mid-chain.txt
    src/__tests__/goldens/graph-render/stash-12-orphan-stash.txt
    src/__tests__/goldens/graph-render/stash-13-detached-head.txt
    src/__tests__/goldens/graph-render/stash-14-merge-tip.txt
    src/__tests__/goldens/graph-render/stash-14-merge-tip.wip.txt
    src/__tests__/goldens/graph-render/stash-15-backdated-stash.txt
    src/__tests__/goldens/graph-render/stash-16-bare-repo.git.txt
    src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.txt
    src/__tests__/goldens/graph-render/stash-17-no-stash-dirty.wip.txt
    src/__tests__/goldens/graph-render/stash-18-many-files.txt
    src/__tests__/goldens/graph-render/stash-18-many-files.wip.txt
    src/__tests__/goldens/graph-render/stash-19-two-backdated.txt
    src/__tests__/goldens/graph-render/stash-20-stash-on-stash.txt
    src/__tests__/goldens/graph-render/stash-21-tagged-stash.txt

## 2026-12-28

The commit HEAD is on carries a HEAD label while no branch is checked out, so a stopped rebase or an old commit checked out shows where you are. Only labels changed, and the ref column is wider where HEAD shares a commit with a branch. No commit changed lane, color or lane name, and no edge moved. Accepted by João on 2026-12-28 from before and after pictures.

Changed goldens:

    src-tauri/git/graph-corpus/goldens/exports/lane-03-detached-old.json
    src-tauri/git/graph-corpus/goldens/exports/lane-12-author-vs-committer.json
    src-tauri/git/graph-corpus/goldens/exports/stash-13-detached-head.json
    src-tauri/git/graph-corpus/goldens/exports/stash-20-stash-on-stash.json
    src-tauri/git/graph-corpus/goldens/graph/lane-03-detached-old.txt
    src-tauri/git/graph-corpus/goldens/graph/lane-12-author-vs-committer.txt
    src-tauri/git/graph-corpus/goldens/graph/stash-13-detached-head.txt
    src-tauri/git/graph-corpus/goldens/graph/stash-20-stash-on-stash.txt
    src/__tests__/goldens/graph-render/lane-03-detached-old.txt
    src/__tests__/goldens/graph-render/lane-12-author-vs-committer.txt
    src/__tests__/goldens/graph-render/stash-13-detached-head.txt
