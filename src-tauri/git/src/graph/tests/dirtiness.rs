mod topic_layouts;
mod worktree_edits;

use std::path::Path;

use super::rule_inputs;
use crate::test_repo::write_file;
use topic_layouts::{place, topic_layout, topic_layout_clean_then_dirty};
use worktree_edits::assert_readings_agree;

#[test]
fn graph_and_dirty_counts_agree_when_clean() {
    assert_readings_agree(|_| {});
}

#[test]
fn graph_and_dirty_counts_agree_when_only_ignored() {
    assert_readings_agree(|repo| write_file(repo, "ignored.txt", "i"));
}

#[test]
fn graph_and_dirty_counts_agree_when_only_untracked() {
    assert_readings_agree(|repo| write_file(repo, "untracked.txt", "u"));
}

#[test]
fn graph_and_dirty_counts_agree_when_only_staged() {
    assert_readings_agree(|repo| {
        write_file(repo, "staged.txt", "s");
        let mut index = repo.index().unwrap();
        index.add_path(Path::new("staged.txt")).unwrap();
        index.write().unwrap();
    });
}

#[test]
fn graph_and_dirty_counts_agree_when_only_unstaged() {
    assert_readings_agree(|repo| write_file(repo, "f2.txt", "modified"));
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

/// A branch tip sorting *below* the stash's parent finds the stash's lane already released, so
/// it keeps its column and only the colour moves.
#[test]
fn dirtiness_recolors_branches_below_the_stash_parent() {
    let clean = topic_layout(&rule_inputs::walk("topic-below-clean", 0, usize::MAX));
    let dirty = topic_layout(&rule_inputs::walk("topic-below-dirty", 0, usize::MAX));

    assert_eq!(clean, (2, 1, 1), "clean: (max_columns, T1 col, T1 color)");
    assert_eq!(dirty, (2, 1, 2), "dirty: (max_columns, T1 col, T1 color)");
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
