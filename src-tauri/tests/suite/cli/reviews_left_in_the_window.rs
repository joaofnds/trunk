mod listings;
mod working_trees;

use crate::cli::fixtures::binary::{review_cli, trunk_review_in};
use crate::cli::fixtures::repositories::{
    bare_repository, comment_in_the_window, repo_with_one_file,
};
use listings::listed;
use working_trees::put_working_tree;

#[test]
fn a_review_of_a_repository_is_listed_from_a_folder_inside_it() {
    let context = repo_with_one_file();
    comment_in_the_window(&context);
    let folder = context.repo_path().join("folder");
    std::fs::create_dir(&folder).unwrap();

    let output = trunk_review_in(&folder, &["list"], context.data_dir());

    assert_eq!(listed(output), 1);
}

#[test]
fn a_review_of_a_repository_is_listed_through_a_symlink_to_it() {
    let context = repo_with_one_file();
    comment_in_the_window(&context);
    let elsewhere = tempfile::tempdir().unwrap();
    let link = elsewhere.path().join("link");
    std::os::unix::fs::symlink(context.repo_path(), &link).unwrap();

    let output = review_cli(&context, &["list", "--repo", link.to_str().unwrap()]);

    assert_eq!(listed(output), 1);
}

#[test]
fn a_review_of_a_bare_repository_is_listed() {
    let context = bare_repository();
    comment_in_the_window(&context);

    let output = review_cli(&context, &["list"]);

    assert_eq!(listed(output), 1);
}

#[test]
fn a_review_of_a_repository_whose_working_tree_is_elsewhere_is_listed() {
    let context = repo_with_one_file();
    let elsewhere = tempfile::tempdir().unwrap();
    put_working_tree(&context, elsewhere.path());
    comment_in_the_window(&context);

    let output = review_cli(&context, &["list"]);

    assert_eq!(listed(output), 1);
}

#[test]
fn a_review_of_a_folder_whose_git_directory_is_bare_is_listed() {
    let context = repo_with_one_file();
    context
        .repo()
        .config()
        .unwrap()
        .set_bool("core.bare", true)
        .unwrap();
    comment_in_the_window(&context);

    let output = review_cli(&context, &["list"]);

    assert_eq!(listed(output), 1);
}
