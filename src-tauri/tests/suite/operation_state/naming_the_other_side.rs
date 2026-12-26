use trunk_git::operation::in_progress::OperationType;
use trunk_lib::operation::merge::MergeBeginResult;

use crate::common::context::TestContext;
use crate::operation_state::fixtures::diverged::diverged_on_one_file;

#[test]
fn merge_branch_begin_non_conflicting_then_continue_creates_merge_commit() {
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
        .build();

    let result = ctx.merge_branch_begin("feature").unwrap();
    let message = match result {
        MergeBeginResult::Ready { message, .. } => message,
        other => panic!("expected Ready for a clean non-ff merge, got {other:?}"),
    };
    let info = ctx.get_operation_state();
    assert_eq!(info.op_type, OperationType::Merge);

    ctx.merge_continue(&message).unwrap();

    let info = ctx.get_operation_state();
    assert_eq!(info.op_type, OperationType::None);
    let repo = ctx.repo();
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    assert_eq!(head.parent_count(), 2);
}

#[test]
fn a_paused_rebase_onto_a_commit_no_branch_points_at_names_the_commit_not_a_branch() {
    let ctx = diverged_on_one_file();
    let onto = ctx.repo().revparse_single("main").unwrap().id();
    let _ = ctx.rebase_branch("main");
    let parent = ctx.repo().find_commit(onto).unwrap().parent_id(0).unwrap();
    ctx.repo()
        .reference(
            "refs/heads/main",
            parent,
            true,
            "move main off the onto commit",
        )
        .unwrap();

    let info = ctx.get_operation_state();

    assert_eq!(info.op_type, OperationType::Rebase);
    assert_eq!(info.target_branch, None);
    assert_eq!(info.onto_oid, Some(onto.into()));
}

#[test]
fn a_paused_rebase_onto_a_tip_two_branches_share_names_the_commit_not_a_guess() {
    let ctx = diverged_on_one_file();
    let repo = ctx.repo();
    let onto = repo
        .revparse_single("main")
        .unwrap()
        .peel_to_commit()
        .unwrap();
    repo.branch("hotfix", &onto, false).unwrap();
    let onto = onto.id();

    let _ = ctx.rebase_branch("main");
    let info = ctx.get_operation_state();

    assert_eq!(info.target_branch, None);
    assert_eq!(info.onto_oid, Some(onto.into()));
}
