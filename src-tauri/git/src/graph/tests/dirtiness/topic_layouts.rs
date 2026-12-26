use crate::graph::tests::rows::{laid_out, row};
use crate::graph::tests::shapes::stashes::topic_and_stash_repo;
use crate::graph_layout::{GraphCommit, GraphResult};
use crate::test_repo::write_file;

/// `max_columns`, then T1's column and colour.
pub(super) type TopicLayout = (usize, usize, usize);

pub(super) fn topic_layout(result: &GraphResult) -> TopicLayout {
    let (column, color) = place(&result.commits, "T1");

    (result.max_columns, column, color)
}

/// The topic's layout clean, then with the worktree dirtied. Built from a repository rather
/// than a capture: this is one of the two tests outside `walk.rs` and `fidelity.rs` that pin the
/// walk's `TOPOLOGICAL | TIME` order, which a committed capture would freeze (count re-measured
/// 2026-12-23 by reversing `walk_order`'s time comparison: the same two failed, and
/// `.claude/rules/commit-graph.md` states the same count. Making `walk_order`'s time comparison
/// always false is a weaker mutant that fails only the stash test of the pair).
pub(super) fn topic_layout_clean_then_dirty(t1_secs: i64) -> (TopicLayout, TopicLayout) {
    let (_directory, mut repo) = topic_and_stash_repo(t1_secs);

    let clean = topic_layout(&laid_out(&mut repo));
    write_file(&repo, "f1.txt", "dirty");
    let dirty = topic_layout(&laid_out(&mut repo));

    (clean, dirty)
}

pub(super) fn place(commits: &[GraphCommit], summary: &str) -> (usize, usize) {
    let c = row(commits, summary);

    (c.column, c.color_index)
}
