use super::context::TestContext;

/// A repository merging `feature` into `main`, stopped on `file.txt`. It read `hello`, and
/// each branch changed it to `<branch> content`.
pub(crate) fn conflicted_file_txt() -> TestContext {
    conflicted_on("file.txt")
}

/// [`conflicted_file_txt`], with the file at `path`.
pub(crate) fn conflicted_on(path: &str) -> TestContext {
    TestContext::builder()
        .with_file(path, "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file(path, "feature content")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file(path, "main content")
        .with_commit("Main commit")
        .with_conflict("feature")
        .build()
}
