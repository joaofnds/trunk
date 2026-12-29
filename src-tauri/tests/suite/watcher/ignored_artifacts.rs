use crate::common::context::TestContext;

pub(super) fn repo_with_an_ignored_artifact() -> TestContext {
    let context = TestContext::builder()
        .with_file("tracked.txt", "tracked")
        .with_commit("initial")
        .build();
    context.write(".gitignore", "artifacts/\n");
    context.write("artifacts/probe.txt", "ignored");

    context
}
