use trunk_lib::operation::in_progress::OperationType;
use trunk_lib::operation::merge::MergeBeginResult;

use crate::common::context::TestContext;

#[test]
fn merge_branch_begin_fast_forward_when_linear() {
    // Feature ahead, main not diverged -> fast-forward, no editor, 1-parent HEAD.
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("feature.txt", "feature work")
        .with_commit("Feature commit")
        .checkout("main")
        .build();

    let result = ctx.merge_branch_begin("feature").unwrap();
    assert!(
        matches!(result, MergeBeginResult::FastForwarded),
        "expected FastForwarded, got {result:?}"
    );

    // Fast-forward merge: HEAD has 1 parent (not a merge commit).
    let repo = ctx.repo();
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    assert_eq!(head.parent_count(), 1);
}

#[test]
fn merge_branch_begin_with_conflict_returns_conflicts() {
    // A conflicting non-ff merge returns the Conflicts variant (NOT an Err) and
    // leaves MERGE_HEAD set for the continue UI.
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "feature content")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .build();

    let result = ctx.merge_branch_begin("feature").unwrap();
    assert!(
        matches!(result, MergeBeginResult::Conflicts),
        "expected Conflicts, got {result:?}"
    );
    let info = ctx.get_operation_state();
    assert_eq!(info.op_type, OperationType::Merge);
}

#[test]
fn merge_abort_clears_merge_state() {
    // Use with_conflict builder to set up merge state reliably
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "feature content")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .with_conflict("feature")
        .build();

    // Repo is now in merge state (from with_conflict)
    let info = ctx.get_operation_state();
    assert_eq!(info.op_type, OperationType::Merge);

    // Abort the merge
    let result = ctx.merge_abort();
    assert!(result.is_ok(), "merge_abort should succeed: {result:?}");

    let info = ctx.get_operation_state();
    assert_eq!(info.op_type, OperationType::None);
}

#[test]
fn rebase_branch_with_no_conflicts_completes() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("feature.txt", "feature work")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("main.txt", "main work")
        .with_commit("Main commit")
        .checkout("feature")
        .build();

    let result = ctx.rebase_branch("main");
    assert!(result.is_ok(), "rebase_branch should succeed: {result:?}");

    let info = ctx.get_operation_state();
    assert_eq!(info.op_type, OperationType::None);
}
