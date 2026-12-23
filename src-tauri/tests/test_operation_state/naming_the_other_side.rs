use trunk_lib::operation::in_progress::OperationType;
use trunk_lib::operation::merge::MergeBeginResult;

use crate::common::context::TestContext;
use crate::fixtures::diverged::diverged_on_one_file;

fn merging_feature_with_a_conflict() -> TestContext {
    TestContext::builder()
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
        .build()
}

#[test]
fn a_merge_whose_message_names_no_branch_names_the_branch_it_merges() {
    let ctx = merging_feature_with_a_conflict();
    std::fs::write(
        ctx.repo().path().join("MERGE_MSG"),
        "Bring in the feature work\n",
    )
    .unwrap();

    let info = ctx.get_operation_state();

    assert_eq!(info.source_branch.as_deref(), Some("feature"));
}

#[test]
fn a_merge_of_a_commit_no_branch_points_at_names_no_source() {
    let ctx = merging_feature_with_a_conflict();
    let repo = ctx.repo();
    std::fs::write(repo.path().join("MERGE_MSG"), "Merge commit 'abc1234'\n").unwrap();
    repo.find_branch("feature", git2::BranchType::Local)
        .unwrap()
        .delete()
        .unwrap();

    let info = ctx.get_operation_state();

    assert_eq!(info.source_branch, None);
}

#[test]
fn a_fetched_branch_keeps_its_name_in_the_merge_banner() {
    let ctx = merging_feature_with_a_conflict();
    std::fs::write(
        ctx.repo().path().join("MERGE_MSG"),
        "Merge branch 'topic' of https://example.invalid/remote into main\n",
    )
    .unwrap();

    assert_eq!(
        ctx.get_operation_state().source_branch.as_deref(),
        Some("topic")
    );
}

#[test]
fn a_tag_merge_names_the_tag() {
    let ctx = merging_feature_with_a_conflict();
    std::fs::write(ctx.repo().path().join("MERGE_MSG"), "Merge tag 'v1'\n").unwrap();

    let info = ctx.get_operation_state();

    assert_eq!(info.source_branch.as_deref(), Some("v1"));
}

#[test]
fn a_merge_of_a_tip_two_branches_share_names_no_source() {
    let ctx = merging_feature_with_a_conflict();
    let repo = ctx.repo();
    std::fs::write(repo.path().join("MERGE_MSG"), "Merge commit 'abc1234'\n").unwrap();
    let feature_tip = repo
        .find_branch("feature", git2::BranchType::Local)
        .unwrap()
        .get()
        .peel_to_commit()
        .unwrap();
    for name in ["release", "zz-release"] {
        repo.branch(name, &feature_tip, false).unwrap();
    }

    let info = ctx.get_operation_state();

    assert_eq!(
        info.source_branch, None,
        "a banner must not guess which of the branches at the merged tip the user merged"
    );
}

#[test]
fn merge_branch_begin_non_conflicting_then_continue_creates_merge_commit() {
    // Divergent changes on DIFFERENT files -> non-ff clean merge. The two-step
    // flow stages on begin (Ready), then merge_continue finalizes the commit.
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
    // Begin staged without committing: still mid-merge with MERGE_HEAD set.
    let info = ctx.get_operation_state();
    assert_eq!(info.op_type, OperationType::Merge);

    // Finalize with the default message.
    ctx.merge_continue(&message).unwrap();

    // After continue, repo is clean and HEAD is a 2-parent merge commit.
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
    assert_eq!(info.onto_oid, Some(onto.to_string()));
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
    assert_eq!(info.onto_oid, Some(onto.to_string()));
}
