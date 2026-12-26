use trunk_git::operation::in_progress::OperationType;

use crate::operation_state::fixtures::diverged::diverged_on_one_file;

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
