use super::context::TestContext;

/// A repository whose `main` records a submodule that its `before` branch lacks.
pub(crate) fn recorded_submodule(name: &str) -> TestContext {
    let ctx = TestContext::builder()
        .with_file("file.txt", "base")
        .with_commit("base")
        .with_branch("before")
        .build();
    ctx.commit_submodule(name);

    ctx
}

/// As `recorded_submodule`, with a second commit in the submodule that `main` does not
/// record.
pub(crate) fn moved_submodule(name: &str) -> TestContext {
    let ctx = recorded_submodule(name);
    ctx.move_submodule(name);

    ctx
}
