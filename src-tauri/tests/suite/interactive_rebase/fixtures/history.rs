use crate::common::context::TestContext;
use crate::interactive_rebase::fixtures::reading::oids_oldest_first;

/// Helper to create a repo with 3 linear commits and return the OIDs.
pub(crate) fn make_three_commit_ctx() -> (TestContext, Vec<git2::Oid>) {
    let ctx = TestContext::builder()
        .with_file("file.txt", "initial")
        .with_commit("Initial commit")
        .with_file("file.txt", "second")
        .with_commit("Second commit")
        .with_file("file.txt", "third")
        .with_commit("Third commit")
        .build();

    let repo = ctx.repo();
    let mut revwalk = repo.revwalk().unwrap();
    revwalk
        .set_sorting(git2::Sort::TOPOLOGICAL | git2::Sort::REVERSE)
        .unwrap();
    revwalk.push_head().unwrap();
    let oids: Vec<git2::Oid> = revwalk.map(|r| r.unwrap()).collect();

    (ctx, oids)
}

/// The machine running this may sign commits by default; a rebase that shells out to
/// `git` would then try to sign every rewritten commit. Local config wins over global.
pub(crate) fn without_commit_signing(ctx: &TestContext) {
    let repo = ctx.repo();
    let mut cfg = repo.config().unwrap();
    cfg.set_bool("commit.gpgsign", false).unwrap();
}

/// Four commits, each touching its own file, so any order applies cleanly.
pub(crate) fn four_commit_ctx() -> (TestContext, Vec<git2::Oid>) {
    let ctx = TestContext::builder()
        .with_file("c1.txt", "one")
        .with_commit("C1")
        .with_file("c2.txt", "two")
        .with_commit("C2")
        .with_file("c3.txt", "three")
        .with_commit("C3")
        .with_file("c4.txt", "four")
        .with_commit("C4")
        .build();
    without_commit_signing(&ctx);
    let oids = oids_oldest_first(&ctx);
    (ctx, oids)
}
