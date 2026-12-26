use git2::Repository;

use crate::graph::tests::rows::{laid_out, stash_and_parent};
use crate::graph::tests::shapes::stashes::stash_on_tip_with_ignore_repo;
use crate::status::{WorkingTree, working_tree};

/// Invariant 1: `graph::snapshot` and the changed files the WIP row counts must never disagree
/// about whether the worktree is dirty, since drift between them reproduces the stash/WIP
/// collision intermittently. `graph::snapshot`'s reading is invisible in `GraphResult`, so the
/// stash's column is the only observable that stands in for it.
pub(super) fn assert_readings_agree(dirty_the_tree: impl Fn(&Repository)) {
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
