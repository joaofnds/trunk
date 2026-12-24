use crate::common::context::TestContext;

/// A feature branch whose one commit conflicts with `main`, checked out on `feature`.
pub(crate) fn diverged_on_one_file() -> TestContext {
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
        .checkout("feature")
        .build()
}
