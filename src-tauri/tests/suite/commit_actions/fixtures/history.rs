use crate::common::context::TestContext;

/// Build a context with two commits for checkout/cherry-pick/revert/reset tests.
/// Returns (ctx, `first_oid`, `second_oid`).
pub(crate) fn build_two_commit_ctx() -> (TestContext, String, String) {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_file("second.txt", "world")
        .with_commit("Second commit")
        .build();

    let repo = ctx.repo();
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    let second_oid = head.id().to_string();
    let first_oid = head.parent(0).unwrap().id().to_string();

    (ctx, first_oid, second_oid)
}
