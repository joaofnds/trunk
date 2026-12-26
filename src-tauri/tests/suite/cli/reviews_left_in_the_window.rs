use std::path::Path;

use crate::cli::fixtures::binary::{review_cli, trunk_review_in};
use crate::cli::fixtures::store::{bare_repository, comment_in_the_window, repo_with_one_file};
use crate::common::context::TestContext;

fn listed(output: &std::process::Output) -> usize {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| line.contains(" open "))
        .count()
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

    assert_eq!(listed(&output), 1);
}

#[test]
fn a_review_of_a_bare_repository_is_listed() {
    let ctx = bare_repository();
    comment_in_the_window(&ctx);

    let output = review_cli(&ctx, &["list"]);

    assert_eq!(listed(&output), 1);
}

#[test]
fn a_review_of_a_repository_whose_working_tree_is_elsewhere_is_listed() {
    let ctx = repo_with_one_file();
    let elsewhere = tempfile::tempdir().unwrap();
    put_working_tree(&ctx, elsewhere.path());
    comment_in_the_window(&ctx);

    let output = review_cli(&ctx, &["list"]);

    assert_eq!(listed(&output), 1);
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

    assert_eq!(listed(&output), 1);
}
