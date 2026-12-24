//! What a dirty worktree moves in the graph, and what reads it as dirty.

use std::path::Path;

use git2::Repository;

use super::rows::{laid_out, row, stash_and_parent};
use super::rule_inputs;
use super::shapes::stashes::{stash_on_tip_with_ignore_repo, topic_and_stash_repo};
use crate::status::{WorkingTree, working_tree};
use crate::types::{GraphCommit, GraphResult};

/// Invariant 1: `graph::snapshot` and the changed files the WIP row counts must never disagree
/// about whether the worktree is dirty, since drift between them reproduces the stash/WIP
/// collision intermittently. `graph::snapshot`'s reading is invisible in `GraphResult`, so the
/// stash's column is the only observable that stands in for it.
fn assert_readings_agree(dirty_the_tree: impl Fn(&Repository)) {
    let (_directory, mut repo) = stash_on_tip_with_ignore_repo();
    dirty_the_tree(&repo);

    let tree = working_tree(&repo).unwrap();
    let result = laid_out(&mut repo);

    let (stash_idx, _) = stash_and_parent(&result.commits);
    let counts_say_dirty = tree != WorkingTree::default();
    let graph_says_dirty = result.commits[stash_idx].column == 1;
    assert_eq!(
        counts_say_dirty, graph_says_dirty,
        "changed files dirty={counts_say_dirty}, graph dirty={graph_says_dirty}"
    );
}

fn write(repo: &Repository, file: &str, content: &str) {
    std::fs::write(repo.workdir().unwrap().join(file), content).unwrap();
}

#[test]
fn graph_and_dirty_counts_agree_when_clean() {
    assert_readings_agree(|_| {});
}

#[test]
fn graph_and_dirty_counts_agree_when_only_ignored() {
    assert_readings_agree(|repo| write(repo, "ignored.txt", "i"));
}

#[test]
fn graph_and_dirty_counts_agree_when_only_untracked() {
    assert_readings_agree(|repo| write(repo, "untracked.txt", "u"));
}

#[test]
fn graph_and_dirty_counts_agree_when_only_staged() {
    assert_readings_agree(|repo| {
        write(repo, "staged.txt", "s");
        let mut index = repo.index().unwrap();
        index.add_path(Path::new("staged.txt")).unwrap();
        index.write().unwrap();
    });
}

#[test]
fn graph_and_dirty_counts_agree_when_only_unstaged() {
    assert_readings_agree(|repo| write(repo, "f2.txt", "modified"));
}

/// `max_columns`, then T1's column and colour.
type TopicLayout = (usize, usize, usize);

fn topic_layout(result: &GraphResult) -> TopicLayout {
    let (column, color) = place(&result.commits, "T1");

    (result.max_columns, column, color)
}

/// The topic's layout clean, then with the worktree dirtied. Built from a repository rather
/// than a capture: this is one of the two tests outside `walk.rs` and `fidelity.rs` that pin the
/// walk's `TOPOLOGICAL | TIME` order, which a committed capture would freeze (count re-measured
/// 2026-12-23 by reversing `walk_order`'s time comparison: the same two failed, and
/// `.claude/rules/commit-graph.md` states the same count. Making `walk_order`'s time comparison
/// always false is a weaker mutant that fails only the stash test of the pair).
fn topic_layout_clean_then_dirty(t1_secs: i64) -> (TopicLayout, TopicLayout) {
    let (_directory, mut repo) = topic_and_stash_repo(t1_secs);

    let clean = topic_layout(&laid_out(&mut repo));
    write(&repo, "f1.txt", "dirty");
    let dirty = topic_layout(&laid_out(&mut repo));

    (clean, dirty)
}

/// The `!worktree_dirty` clause in `.claude/rules/commit-graph.md`: a branching stash
/// consumes a lane and a colour that an inline stash does not, and stashes are placed before
/// branch tips. A branch tip sorting between the stash and the stash's parent finds that lane
/// still held, so it shifts a column right and a colour along. Accepted trade, pinned here so
/// it cannot change unnoticed.
#[test]
fn dirtiness_relayouts_unrelated_branches() {
    let (clean, dirty) = topic_layout_clean_then_dirty(3000);

    assert_eq!(clean, (2, 1, 1), "clean: (max_columns, T1 col, T1 color)");
    assert_eq!(dirty, (3, 2, 2), "dirty: (max_columns, T1 col, T1 color)");
}

/// The other half of D6, and the bound on it: a branch tip sorting *below* the stash's parent
/// finds the stash's lane already released, so it keeps its column and only the colour moves.
#[test]
fn dirtiness_recolors_branches_below_the_stash_parent() {
    let clean = topic_layout(&rule_inputs::walk("topic-below-clean", 0, usize::MAX));
    let dirty = topic_layout(&rule_inputs::walk("topic-below-dirty", 0, usize::MAX));

    assert_eq!(clean, (2, 1, 1), "clean: (max_columns, T1 col, T1 color)");
    assert_eq!(dirty, (2, 1, 2), "dirty: (max_columns, T1 col, T1 color)");
}

/// (column, colour) for one row, the pair the rule file's dirty-path bullet demands.
fn place(commits: &[GraphCommit], summary: &str) -> (usize, usize) {
    let c = row(commits, summary);

    (c.column, c.color_index)
}

/// The working tree outranks the tracked upstream for the HEAD lane. While it is dirty the
/// unpulled chain places like any other branch, so nothing sits between the WIP row and
/// HEAD's tip.
#[test]
fn a_dirty_worktree_outranks_the_upstream_for_the_head_lane() {
    let clean = rule_inputs::commits("behind-upstream");
    let dirty = rule_inputs::commits("behind-upstream-dirty");

    assert_eq!(
        ["up5", "up4", "up3"].map(|summary| place(&clean, summary)),
        [(0, 0); 3],
        "clean: the unpulled chain shares the HEAD lane in HEAD's colour"
    );
    assert_eq!(
        place(&clean, "base2"),
        (0, 0),
        "clean: the head tip owns lane 0"
    );

    let (ext_col, ext_color) = place(&dirty, "up5");
    assert!(
        ext_col >= 1,
        "dirty: the working tree owns lane 0, so the unpulled chain forks right, got column {ext_col}"
    );
    assert!(
        ext_color >= 1,
        "dirty: an outranked upstream loses HEAD's colour, got colour {ext_color}"
    );
    assert_eq!(
        ["up4", "up3"].map(|summary| place(&dirty, summary)),
        [(ext_col, ext_color); 2],
        "dirty: the rest stays on the chain up5 opened"
    );
    assert_eq!(
        place(&dirty, "base2"),
        (0, 0),
        "dirty: the head tip keeps lane 0 and HEAD's colour"
    );
}

/// The same for the walk-order tie-break arm: with no tracked upstream a local continuation holds
/// the lane while the worktree is clean, and forks right the moment the working tree wants it.
#[test]
fn a_dirty_worktree_outranks_the_tiebreak_continuation_for_the_head_lane() {
    let clean = rule_inputs::commits("non-upstream-continuation");
    let dirty = rule_inputs::commits("non-upstream-continuation-dirty");

    let (clean_col, clean_color) = place(&clean, "later1");
    assert_eq!(clean_col, 0, "clean: the continuation holds the HEAD lane");
    assert!(
        clean_color >= 1,
        "clean: a continuation that is not the tracked upstream holds it under its own colour, got colour {clean_color}"
    );
    assert_eq!(
        place(&clean, "base2"),
        (0, 0),
        "clean: the head tip owns lane 0"
    );

    let (dirty_col, dirty_color) = place(&dirty, "later1");
    assert!(
        dirty_col >= 1,
        "dirty: the working tree owns lane 0, so the continuation forks right, got column {dirty_col}"
    );
    assert!(
        dirty_color >= 1,
        "dirty: the continuation keeps a colour of its own, got colour {dirty_color}"
    );
    assert_eq!(
        place(&dirty, "base2"),
        (0, 0),
        "dirty: the head tip keeps lane 0 and HEAD's colour"
    );
}
