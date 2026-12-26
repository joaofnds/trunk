use std::path::Path;
use std::process::Output;

use crate::cli::fixtures::binary::{printed, review_cli, trunk_review_in};
use crate::cli::fixtures::repositories::{
    bare_repository, comment_in_the_window, repo_with_one_file,
};
use crate::common::context::TestContext;

fn listed(answer: Output) -> usize {
    printed(answer).lines().count()
}

fn put_working_tree(ctx: &TestContext, elsewhere: &Path) {
    let elsewhere = elsewhere.canonicalize().unwrap();
    ctx.repo()
        .config()
        .unwrap()
        .set_str("core.worktree", elsewhere.to_str().unwrap())
        .unwrap();
}

#[test]
fn a_review_of_a_repository_is_listed_from_a_folder_inside_it() {
    let ctx = repo_with_one_file();
    comment_in_the_window(&ctx);
    let folder = ctx.repo_path().join("folder");
    std::fs::create_dir(&folder).unwrap();

    let output = trunk_review_in(&folder, &["list"], ctx.data_dir());

    assert_eq!(listed(output), 1);
}

#[test]
fn a_review_of_a_repository_is_listed_through_a_symlink_to_it() {
    let ctx = repo_with_one_file();
    comment_in_the_window(&ctx);
    let elsewhere = tempfile::tempdir().unwrap();
    let link = elsewhere.path().join("link");
    std::os::unix::fs::symlink(ctx.repo_path(), &link).unwrap();

    let output = review_cli(&ctx, &["list", "--repo", link.to_str().unwrap()]);

    assert_eq!(listed(output), 1);
}

#[test]
fn a_review_of_a_bare_repository_is_listed() {
    let ctx = bare_repository();
    comment_in_the_window(&ctx);

    let output = review_cli(&ctx, &["list"]);

    assert_eq!(listed(output), 1);
}

#[test]
fn a_review_of_a_repository_whose_working_tree_is_elsewhere_is_listed() {
    let ctx = repo_with_one_file();
    let elsewhere = tempfile::tempdir().unwrap();
    put_working_tree(&ctx, elsewhere.path());
    comment_in_the_window(&ctx);

    let output = review_cli(&ctx, &["list"]);

    assert_eq!(listed(output), 1);
}

#[test]
fn a_review_of_a_folder_whose_git_directory_is_bare_is_listed() {
    let ctx = repo_with_one_file();
    ctx.repo()
        .config()
        .unwrap()
        .set_bool("core.bare", true)
        .unwrap();
    comment_in_the_window(&ctx);

    let output = review_cli(&ctx, &["list"]);

    assert_eq!(listed(output), 1);
}
