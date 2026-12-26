use std::fs;
use std::os::unix::fs::symlink;

use super::fixture::{
    conflicted_between, deleted_on_the_incoming_side, read, record_every_side_as,
    replace_the_incoming_side,
};
use crate::error::Code;
use crate::test_repo::TestRepository;
use crate::test_repo::stops::merge_stopped_on_a_conflict;

fn refusal(repository: &TestRepository) -> Code {
    read(repository, "file.txt").unwrap_err().code
}

#[test]
fn where_the_file_has_no_conflict() {
    let repository = TestRepository::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .build();

    assert_eq!(refusal(&repository), Code::NotConflicted);
}

#[test]
fn where_the_file_is_missing_from_the_working_tree() {
    let repository = merge_stopped_on_a_conflict();
    fs::remove_file(repository.repo_path().join("file.txt")).unwrap();

    assert_eq!(refusal(&repository), Code::MissingFile);
}

#[test]
fn where_the_sides_are_links() {
    let repository = merge_stopped_on_a_conflict();
    record_every_side_as(&repository, 0o120_000);

    assert_eq!(refusal(&repository), Code::LinkConflict);
}

#[test]
fn where_a_link_stands_in_the_files_place() {
    let repository = merge_stopped_on_a_conflict();
    let outside = tempfile::tempdir().unwrap();
    let secret = outside.path().join("secret.txt");
    let file = repository.repo_path().join("file.txt");
    fs::rename(&file, &secret).unwrap();
    symlink(&secret, &file).unwrap();

    assert_eq!(refusal(&repository), Code::MissingFile);
}

#[test]
fn where_the_file_is_not_utf_8() {
    let repository = merge_stopped_on_a_conflict();
    repository.write(
        "file.txt",
        b"<<<<<<< HEAD\n\xff\xfe\n=======\nfeature content\n>>>>>>> feature\n",
    );

    assert_eq!(refusal(&repository), Code::BinaryConflict);
}

#[test]
fn where_the_file_is_binary() {
    let repository = conflicted_between(["base\0", "ours\0", "theirs\0"]);

    assert_eq!(refusal(&repository), Code::BinaryConflict);
}

#[test]
fn where_only_one_side_is_binary() {
    let repository = merge_stopped_on_a_conflict();
    replace_the_incoming_side(&repository, b"incoming\0version");

    assert_eq!(refusal(&repository), Code::BinaryConflict);
}

#[test]
fn where_the_markers_do_not_close() {
    let repository = merge_stopped_on_a_conflict();
    repository.write(
        "file.txt",
        "<<<<<<< HEAD\nmain content\n=======\nfeature content\n",
    );

    assert_eq!(refusal(&repository), Code::UnclosedConflict);
}

#[test]
fn where_the_incoming_side_deleted_the_file() {
    assert_eq!(
        refusal(&deleted_on_the_incoming_side()),
        Code::DeleteConflict
    );
}

#[test]
fn where_the_current_side_deleted_the_file() {
    let repository = TestRepository::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "feature content")
        .with_commit("Feature commit")
        .checkout("main")
        .with_removed_file("file.txt")
        .with_commit("Delete the file")
        .with_conflict("feature")
        .build();

    assert_eq!(refusal(&repository), Code::DeleteConflict);
}
