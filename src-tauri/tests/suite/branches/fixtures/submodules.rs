use std::path::Path;
use trunk_git::test_repo::by;

use git2::FileMode;

use crate::common::context::TestContext;
use crate::common::submodules::commit_submodule;

/// `main` records a submodule at `module`, where the `vendored` branch has files.
pub(crate) fn submodule_with_files_in_its_place_on_vendored() -> TestContext {
    let ctx = TestContext::builder()
        .with_file("file.txt", "base")
        .with_commit("base")
        .with_branch("vendored")
        .checkout("vendored")
        .with_file("module/inner.txt", "vendored")
        .with_commit("vendored")
        .checkout("main")
        .build();
    commit_submodule(&ctx, "module");

    ctx
}

/// `main` has files in `module`, where the `linked` branch records a submodule.
pub(crate) fn files_with_a_submodule_in_their_place_on_linked() -> TestContext {
    let ctx = TestContext::builder()
        .with_file("module/inner.txt", "vendored")
        .with_commit("base")
        .build();
    let repo = ctx.repo();
    let main = repo.head().unwrap().peel_to_commit().unwrap();
    let mut tree = repo.treebuilder(None).unwrap();
    tree.insert("module", main.id(), FileMode::Commit.into())
        .unwrap();
    let signature = by("Mia", 100);
    repo.commit(
        Some("refs/heads/linked"),
        &signature,
        &signature,
        "linked",
        &repo.find_tree(tree.write().unwrap()).unwrap(),
        &[&main],
    )
    .unwrap();

    ctx
}

pub(crate) fn assert_not_staged(ctx: &TestContext, name: &str) {
    let staged = ctx.repo().index().unwrap().get_path(Path::new(name), 0);
    assert!(staged.is_none(), "expected '{name}' to be out of the index");
}
