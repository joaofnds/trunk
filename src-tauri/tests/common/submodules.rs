use std::path::Path;

use trunk_git::test_repo::commit_files;

use super::context::TestContext;

/// A repository whose `main` records a submodule that its `before` branch lacks.
pub(crate) fn recorded_submodule(name: &str) -> TestContext {
    let ctx = TestContext::builder()
        .with_file("file.txt", "base")
        .with_commit("base")
        .with_branch("before")
        .build();
    commit_submodule(&ctx, name);

    ctx
}

/// As `recorded_submodule`, with a second commit in the submodule that `main` does not
/// record.
pub(crate) fn moved_submodule(name: &str) -> TestContext {
    let ctx = recorded_submodule(name);
    let submodule = git2::Repository::open(ctx.repo_path().join(name)).unwrap();
    commit_files(&submodule, &[("inner.txt", Some("second"))]);

    ctx
}

pub(crate) fn commit_submodule(ctx: &TestContext, name: &str) {
    let submodule = git2::Repository::init(ctx.repo_path().join(name)).unwrap();
    commit_files(&submodule, &[("inner.txt", Some("first"))]);
    stage_submodule(ctx, name);
    commit_files(&ctx.repo(), &[]);
}

pub(crate) fn stage_submodule(ctx: &TestContext, name: &str) {
    let repo = ctx.repo();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new(name)).unwrap();
    index.write().unwrap();
}
