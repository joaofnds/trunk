use trunk_git::error::Code;
use trunk_git::test_repo::commit_files;

use crate::common::context::TestContext;
use crate::common::submodules::{moved_submodule, stage_submodule};

#[test]
fn stash_save_refuses_a_staged_submodule_and_leaves_it_staged() {
    let ctx = moved_submodule("module");
    stage_submodule(&ctx, "module");

    let refused = ctx.stash_save("wip").unwrap_err();

    assert_eq!(refused.code, Code::Unsupported);
    assert_eq!(ctx.list_stashes().unwrap(), []);
    ctx.assert_file_staged("module");
}

#[test]
fn stash_save_refuses_a_submodule_staged_over_a_file() {
    let ctx = TestContext::builder()
        .with_file("module", "a file")
        .with_commit("base")
        .build();
    std::fs::remove_file(ctx.repo_path().join("module")).unwrap();
    let submodule = git2::Repository::init(ctx.repo_path().join("module")).unwrap();
    commit_files(&submodule, &[("inner.txt", Some("first"))]);
    stage_submodule(&ctx, "module");

    let refused = ctx.stash_save("wip").unwrap_err();

    assert_eq!(refused.code, Code::Unsupported);
    assert_eq!(ctx.list_stashes().unwrap(), []);
    ctx.assert_file_staged("module");
}
