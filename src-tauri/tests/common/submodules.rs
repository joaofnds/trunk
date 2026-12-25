use std::path::Path;

use trunk_git::test_repo::commit_files;

use super::context::TestContext;

/// A repository that recorded the submodule's first commit, with its second checked out.
pub(crate) fn moved_submodule(name: &str) -> TestContext {
    let ctx = TestContext::builder()
        .with_file("file.txt", "base")
        .with_commit("base")
        .build();
    let submodule = git2::Repository::init(ctx.repo_path().join(name)).unwrap();
    commit_files(&submodule, &[("inner.txt", Some("first"))]);
    stage_submodule(&ctx, name);
    commit_files(&ctx.repo(), &[]);
    commit_files(&submodule, &[("inner.txt", Some("second"))]);

    ctx
}

pub(crate) fn stage_submodule(ctx: &TestContext, name: &str) {
    let repo = ctx.repo();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new(name)).unwrap();
    index.write().unwrap();
}
