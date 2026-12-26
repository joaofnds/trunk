use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt as _, symlink};

use super::fixture::{
    deleted_on_the_incoming_side, is_conflicted, read, record_every_side_as,
    replace_the_incoming_side, save_over,
};
use crate::error::Code;
use crate::git_process::on_path;
use crate::operation::merge;
use crate::test_repo::stops::merge_stopped_on_a_conflict;
use crate::test_repo::{TestRepository, stage_path};

/// Saves over `revision` and says why it was refused.
fn refusal(repository: &TestRepository, revision: &str) -> Code {
    save_over(repository, "file.txt", "draft", revision)
        .unwrap_err()
        .code
}

fn revision_of(repository: &TestRepository) -> String {
    read(repository, "file.txt").unwrap().revision
}

#[test]
fn are_never_written_over_a_later_edit() {
    let repository = merge_stopped_on_a_conflict();
    let revision = revision_of(&repository);
    repository.write("file.txt", "a later edit");

    assert_eq!(refusal(&repository, &revision), Code::ConflictChanged);
    repository.assert_file_content("file.txt", "a later edit");
    assert!(is_conflicted(&repository));
}

#[test]
fn are_never_written_once_a_side_changed() {
    let repository = merge_stopped_on_a_conflict();
    let revision = revision_of(&repository);
    let before = fs::read_to_string(repository.repo_path().join("file.txt")).unwrap();
    replace_the_incoming_side(&repository, b"another incoming side");

    assert_eq!(refusal(&repository, &revision), Code::ConflictChanged);
    repository.assert_file_content("file.txt", &before);
}

/// The size of the markers says where each conflict is, so a draft made with another size
/// answered other conflicts.
#[test]
fn are_never_written_once_the_markers_have_another_size() {
    let repository = merge_stopped_on_a_conflict();
    let revision = revision_of(&repository);
    repository.write(".gitattributes", "file.txt conflict-marker-size=12\n");

    assert_eq!(refusal(&repository, &revision), Code::ConflictChanged);
    assert!(is_conflicted(&repository));
}

#[test]
fn are_never_written_once_the_merge_was_aborted() {
    let repository = merge_stopped_on_a_conflict();
    let revision = revision_of(&repository);
    merge::abort(&repository.repo(), on_path).unwrap();

    assert_eq!(refusal(&repository, &revision), Code::NotConflicted);
    repository.assert_file_content("file.txt", "main content");
}

#[test]
fn are_never_written_once_another_writer_resolved_the_file_meanwhile() {
    let repository = merge_stopped_on_a_conflict();
    let revision = revision_of(&repository);
    let before = fs::read_to_string(repository.repo_path().join("file.txt")).unwrap();

    let refused = repository
        .act_while_another_writer(
            |_| (),
            |repo, ()| stage_path(repo, "file.txt"),
            || save_over(&repository, "file.txt", "draft", &revision),
        )
        .unwrap_err();

    assert_eq!(refused.code, Code::NotConflicted);
    repository.assert_file_content("file.txt", &before);
}

#[test]
fn are_never_written_over_a_binary_side() {
    let repository = merge_stopped_on_a_conflict();
    let revision = revision_of(&repository);
    let before = fs::read_to_string(repository.repo_path().join("file.txt")).unwrap();
    replace_the_incoming_side(&repository, b"incoming\0version");

    assert_eq!(refusal(&repository, &revision), Code::BinaryConflict);
    repository.assert_file_content("file.txt", &before);
    assert!(is_conflicted(&repository));
}

#[test]
fn are_never_written_where_a_side_deleted_the_file() {
    let repository = deleted_on_the_incoming_side();

    assert_eq!(refusal(&repository, ""), Code::DeleteConflict);
    repository.assert_file_content("file.txt", "main content");
    assert!(is_conflicted(&repository));
}

#[test]
fn are_never_written_where_the_sides_are_links() {
    let repository = merge_stopped_on_a_conflict();
    let revision = revision_of(&repository);
    let before = fs::read_to_string(repository.repo_path().join("file.txt")).unwrap();
    record_every_side_as(&repository, 0o120_000);

    assert_eq!(refusal(&repository, &revision), Code::LinkConflict);
    repository.assert_file_content("file.txt", &before);
}

#[test]
fn are_never_written_through_a_link_in_the_files_place() {
    let repository = merge_stopped_on_a_conflict();
    let revision = revision_of(&repository);
    let outside = tempfile::tempdir().unwrap();
    let secret = outside.path().join("secret.txt");
    let file = repository.repo_path().join("file.txt");
    fs::rename(&file, &secret).unwrap();
    let before = fs::read(&secret).unwrap();
    symlink(&secret, &file).unwrap();

    assert_eq!(refusal(&repository, &revision), Code::ConflictChanged);
    assert_eq!(fs::read(secret).unwrap(), before);
    assert!(file.is_symlink());
}

#[test]
fn are_never_written_through_a_link_in_the_folders_place() {
    let repository = TestRepository::builder()
        .with_a_conflict_over("dir/file.txt")
        .build();
    let revision = read(&repository, "dir/file.txt").unwrap().revision;
    let outside = tempfile::tempdir().unwrap();
    let moved = outside.path().join("dir");
    let dir = repository.repo_path().join("dir");
    fs::rename(&dir, &moved).unwrap();
    let before = fs::read(moved.join("file.txt")).unwrap();
    symlink(&moved, &dir).unwrap();

    let refused = save_over(&repository, "dir/file.txt", "draft", &revision).unwrap_err();

    assert_eq!(refused.code, Code::ConflictChanged);
    assert_eq!(fs::read(moved.join("file.txt")).unwrap(), before);
}

#[test]
fn say_why_the_file_cannot_be_read() {
    let repository = merge_stopped_on_a_conflict();
    let revision = revision_of(&repository);
    let file = repository.repo_path().join("file.txt");
    fs::set_permissions(file, Permissions::from_mode(0o000)).unwrap();

    let refused = save_over(&repository, "file.txt", "draft", &revision).unwrap_err();

    assert_eq!(refused.code, Code::IoError);
    assert_eq!(refused.message, "file.txt: Permission denied (os error 13)");
}
