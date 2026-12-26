use trunk_lib::operation::in_progress::OperationType;
use trunk_lib::operation::merge::MergeBeginResult;

use crate::common::conflicts::conflicted_file_txt;
use crate::common::context::TestContext;

#[test]
fn merge_branch_begin_fast_forward_when_linear() {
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

    let repo = ctx.repo();
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    assert_eq!(head.parent_count(), 1);
}

#[test]
fn merge_branch_begin_with_conflict_returns_conflicts() {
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
    let ctx = conflicted_file_txt();

    let info = ctx.get_operation_state();
    assert_eq!(info.op_type, OperationType::Merge);

    let result = ctx.merge_abort();
    assert!(result.is_ok(), "merge_abort should succeed: {result:?}");

    let info = ctx.get_operation_state();
    assert_eq!(info.op_type, OperationType::None);
}

#[test]
fn a_rebase_that_meets_no_conflict_puts_the_branch_on_top_of_the_other() {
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

    ctx.rebase_branch("main").unwrap();

    assert_eq!(ctx.get_operation_state().op_type, OperationType::None);
    ctx.assert_head_at("feature");
    ctx.assert_head_message("Feature commit");
    assert_eq!(ctx.resolve_ref("HEAD~1"), ctx.resolve_ref("main"));
}
