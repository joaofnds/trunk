use crate::common::context::TestContext;

pub(super) fn repo_with_an_ignored_artifact() -> TestContext {
    let context = TestContext::builder()
        .with_file("tracked.txt", "tracked")
        .with_commit("initial")
        .build();
    std::fs::write(context.repo_path().join(".gitignore"), "artifacts/\n").unwrap();
    std::fs::create_dir(context.repo_path().join("artifacts")).unwrap();
    std::fs::write(context.repo_path().join("artifacts/probe.txt"), "ignored").unwrap();
    context
}
