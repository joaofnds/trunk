use std::path::Path;

use trunk_git::test_repo::commit_files;

use crate::common::context::TestContext;

/// The submodule `name` is committed at its first commit and staged at its second.
pub(crate) fn staged_submodule_bump(name: &str) -> TestContext {
    let ctx = TestContext::builder()
        .with_file("file.txt", "base")
        .with_commit("base")
        .build();
    let submodule = git2::Repository::init(ctx.repo_path().join(name)).unwrap();
    commit_files(&submodule, &[("inner.txt", Some("first"))]);
    stage(&ctx.repo(), name);
    commit_files(&ctx.repo(), &[]);
    commit_files(&submodule, &[("inner.txt", Some("second"))]);
    stage(&ctx.repo(), name);

    ctx
}

fn stage(repo: &git2::Repository, name: &str) {
    let mut index = repo.index().unwrap();
    index.add_path(Path::new(name)).unwrap();
    index.write().unwrap();
}
