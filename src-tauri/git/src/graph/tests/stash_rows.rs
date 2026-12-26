mod row_rules;

use super::rows::{laid_out, row_of, summaries};
use super::rule_inputs;
use super::shapes::backdated_stashes::{tagged_stash_repo, two_backdated_stashes_repo};
use crate::graph_layout::EdgeType;
use row_rules::assert_no_stash_internals;

#[test]
fn backdated_stash_sorts_above_its_parent() {
    let result = rule_inputs::walk("backdated-stash", 0, usize::MAX);
    let commits = &result.commits;

    let stash_row = commits
        .iter()
        .position(|c| c.is_stash)
        .expect("no stash row emitted");
    let parent_row = row_of(commits, "Add app");
    assert!(
        stash_row < parent_row,
        "stash must sort above its parent, got stash={stash_row} parent={parent_row} in {:?}",
        summaries(commits)
    );
    assert_eq!(
        commits[stash_row].column, commits[parent_row].column,
        "a clean worktree should place the stash inline at its parent's column"
    );
    assert_eq!(result.max_columns, 1, "inline stash needs no second column");
    assert!(
        !commits[parent_row].is_branch_tip,
        "the stash re-occupies the lane, so its parent is no longer a branch tip"
    );
    assert_no_stash_internals(commits);
}

#[test]
fn tagged_stash_is_not_duplicated() {
    let (_directory, mut repo) = tagged_stash_repo();
    let stash_oid = repo.refname_to_id("refs/stash").unwrap();

    let result = laid_out(&mut repo);
    let commits = &result.commits;

    let stash_rows: Vec<_> = commits
        .iter()
        .filter(|c| c.oid == stash_oid.into())
        .collect();
    assert_eq!(
        stash_rows.len(),
        1,
        "a tagged stash must occupy exactly one row, got {:?}",
        summaries(commits)
    );
    assert!(
        stash_rows[0].is_stash,
        "the surviving row must be the stash"
    );
    assert!(
        !stash_rows[0].is_merge,
        "a stash's extra parents are internal state, not a merge"
    );
    assert_eq!(
        result.max_columns,
        1,
        "one clean lane, got {:?}",
        summaries(commits)
    );
    assert_no_stash_internals(commits);
}

#[test]
fn stash_on_stash_chain_orders_child_first() {
    let commits = rule_inputs::commits("stash-on-stash");

    let b_row = row_of(&commits, "On (no branch): stash B");
    let a_row = row_of(&commits, "On main: stash A");
    let base_row = row_of(&commits, "Add app");
    assert!(
        b_row < a_row && a_row < base_row,
        "expected B above A above the base commit, got B={b_row} A={a_row} base={base_row} in {:?}",
        summaries(&commits)
    );
    assert!(commits[b_row].is_stash, "B must be flagged as a stash");
    assert!(commits[a_row].is_stash, "A must be flagged as a stash");
    assert_no_stash_internals(&commits);
}

#[test]
fn two_backdated_stashes_on_one_parent() {
    let (_directory, mut repo) = two_backdated_stashes_repo();

    let result = laid_out(&mut repo);
    let commits = &result.commits;

    let newer_row = row_of(commits, "On main: newer backdated");
    let older_row = row_of(commits, "On main: older backdated");
    let parent_row = row_of(commits, "Add app");
    assert!(
        newer_row < parent_row && older_row < parent_row,
        "both stashes must sort above their parent, got newer={newer_row} older={older_row} parent={parent_row}"
    );
    assert_eq!(
        commits[newer_row].column, commits[parent_row].column,
        "the newer stash takes its parent's lane"
    );
    assert_eq!(
        commits[older_row].column,
        commits[parent_row].column + 1,
        "the older stash finds that lane held and branches one column right"
    );
    assert_no_stash_internals(commits);
}

/// Pushing the stash into the walk makes its parent reachable again, so the row comes
/// back and the dashed connector has something to land on. The cost is that `reset --hard`
/// no longer visually removes a commit a stash still holds. Dropping the stash does.
#[test]
fn orphan_stash_shows_its_parent() {
    let commits = rule_inputs::commits("orphan-stash");

    let stash_row = commits
        .iter()
        .position(|c| c.is_stash)
        .expect("no stash row emitted");
    let parent_row = row_of(&commits, "Add app");
    assert!(
        stash_row < parent_row,
        "the stash must sort above the parent it holds, got stash={stash_row} parent={parent_row}"
    );

    let stash_col = commits[stash_row].column;
    assert!(
        commits[stash_row].edges.iter().any(|e| {
            matches!(e.edge_type, EdgeType::Straight)
                && e.from_column == stash_col
                && e.to_column == stash_col
                && e.dashed
        }),
        "the stash must emit a dashed connector at its own column, edges: {:?}",
        commits[stash_row].edges
    );
}

/// Asserted over every captured shape whose ordering the timestamp merge could invert, and
/// not over plain linear history, which could never violate it.
mod first_parent_never_sorts_above_its_child {
    use super::row_rules::assert_no_first_parent_above_its_child;

    #[test]
    fn with_a_backdated_stash() {
        assert_no_first_parent_above_its_child("backdated-stash");
    }

    #[test]
    fn with_a_tagged_stash() {
        assert_no_first_parent_above_its_child("tagged-stash");
    }

    #[test]
    fn with_a_stash_on_a_stash() {
        assert_no_first_parent_above_its_child("stash-on-stash");
    }

    #[test]
    fn with_two_backdated_stashes() {
        assert_no_first_parent_above_its_child("two-backdated-stashes");
    }

    #[test]
    fn with_an_orphan_stash() {
        assert_no_first_parent_above_its_child("orphan-stash");
    }
}

mod no_oid_appears_twice {
    use super::row_rules::assert_no_oid_twice;

    #[test]
    fn with_a_backdated_stash() {
        assert_no_oid_twice("backdated-stash");
    }

    #[test]
    fn with_a_tagged_stash() {
        assert_no_oid_twice("tagged-stash");
    }

    #[test]
    fn with_a_stash_on_a_stash() {
        assert_no_oid_twice("stash-on-stash");
    }

    #[test]
    fn with_two_backdated_stashes() {
        assert_no_oid_twice("two-backdated-stashes");
    }

    #[test]
    fn with_an_orphan_stash() {
        assert_no_oid_twice("orphan-stash");
    }
}
