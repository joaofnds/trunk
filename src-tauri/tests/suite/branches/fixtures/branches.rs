use crate::common::context::TestContext;

/// `main` holds `a`, `b` and `c` at "base"; `feat` changes `a` and `b`.
pub(crate) fn repo_where_feat_changes_a_and_b() -> TestContext {
    TestContext::builder()
        .with_file("a", "base")
        .with_file("b", "base")
        .with_file("c", "base")
        .with_commit("Initial commit")
        .with_branch("feat")
        .checkout("feat")
        .with_file("a", "feat")
        .with_file("b", "feat")
        .with_commit("Feature edit")
        .checkout("main")
        .build()
}

pub(crate) fn force_branch(ctx: &TestContext, branch: &str, oid: &str) {
    let repo = ctx.repo();
    let commit = repo.find_commit(git2::Oid::from_str(oid).unwrap()).unwrap();
    repo.branch(branch, &commit, true).unwrap();
}

pub(crate) fn branch_with_two_commits_of_its_own() -> TestContext {
    TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("a.txt", "a")
        .with_commit("First feature commit")
        .with_file("b.txt", "b")
        .with_commit("Second feature commit")
        .checkout("main")
        .build()
}
