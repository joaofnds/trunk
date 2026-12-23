use trunk_git::error::Code;

use crate::interactive_rebase::fixtures::history::make_three_commit_ctx;

#[test]
fn get_fork_point_returns_merge_base() {
    let (ctx, oids) = make_three_commit_ctx();

    // Create a branch at the initial commit
    {
        let repo = ctx.repo();
        let initial_commit = repo.find_commit(oids[0]).unwrap();
        repo.branch("feature", &initial_commit, false).unwrap();
    }

    let result = ctx.rebase_todo_from_branch("feature").unwrap();

    assert_eq!(
        result.base_oid,
        Some(oids[0].to_string()),
        "Fork point should be the initial commit (merge-base of feature and HEAD)"
    );
}

#[test]
fn get_fork_point_of_a_branch_with_unrelated_history_says_so() {
    let (ctx, _) = make_three_commit_ctx();
    {
        let repo = ctx.repo();
        let tree = repo
            .find_tree(repo.treebuilder(None).unwrap().write().unwrap())
            .unwrap();
        let sig = repo.signature().unwrap();
        repo.commit(
            Some("refs/heads/orphan"),
            &sig,
            &sig,
            "Unrelated root",
            &tree,
            &[],
        )
        .unwrap();
    }

    let err = ctx.rebase_todo_from_branch("orphan").unwrap_err();

    assert_eq!(err.code, Code::ForkPointError);
    assert_eq!(
        err.message,
        "orphan shares no history with the current branch"
    );
}

#[test]
fn get_fork_point_of_a_branch_that_does_not_resolve_is_a_fork_point_error() {
    let (ctx, _) = make_three_commit_ctx();

    let err = ctx.rebase_todo_from_branch("no-such-branch").unwrap_err();

    assert_eq!(err.code, Code::ForkPointError);
}
