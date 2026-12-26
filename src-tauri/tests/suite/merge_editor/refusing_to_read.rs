use trunk_git::error::Code;

use crate::common::conflicts::conflicted_file_txt;
use crate::common::context::TestContext;
use crate::merge_editor::fixtures::conflicts::{
    conflicted_binary_file, deleted_on_the_incoming_side, record_both_sides_as,
};

#[test]
fn get_merge_sides_refuses_a_file_missing_from_the_working_tree() {
    let ctx = conflicted_file_txt();
    std::fs::remove_file(ctx.repo_path().join("file.txt")).unwrap();

    let err = ctx.get_merge_sides("file.txt").unwrap_err();

    assert_eq!(err.code, Code::MissingFile);
}

#[test]
fn get_merge_sides_refuses_a_conflict_between_two_links() {
    let ctx = conflicted_file_txt();
    record_both_sides_as(&ctx, "file.txt", 0o120_000);

    let err = ctx.get_merge_sides("file.txt").unwrap_err();

    assert_eq!(err.code, Code::LinkConflict);
}

#[cfg(unix)]
#[test]
fn get_merge_sides_does_not_follow_a_link_in_the_working_tree() {
    let ctx = conflicted_file_txt();
    let outside = tempfile::tempdir().unwrap();
    let secret = outside.path().join("secret.txt");
    std::fs::write(
        &secret,
        "<<<<<<< HEAD\nsecret\n=======\nx\n>>>>>>> feature\n",
    )
    .unwrap();
    let file = ctx.repo_path().join("file.txt");
    std::fs::remove_file(&file).unwrap();
    std::os::unix::fs::symlink(&secret, &file).unwrap();

    let err = ctx.get_merge_sides("file.txt").unwrap_err();

    assert_eq!(err.code, Code::MissingFile);
}

#[test]
fn get_merge_sides_refuses_a_working_file_that_is_not_utf8() {
    let ctx = conflicted_file_txt();
    std::fs::write(
        ctx.repo_path().join("file.txt"),
        b"<<<<<<< HEAD\n\xff\xfe\n=======\nfeature content\n>>>>>>> feature\n",
    )
    .unwrap();

    let err = ctx.get_merge_sides("file.txt").unwrap_err();

    assert_eq!(err.code, Code::BinaryConflict);
}

#[test]
fn get_merge_sides_refuses_a_conflict_whose_markers_do_not_close() {
    let ctx = conflicted_file_txt();
    std::fs::write(
        ctx.repo_path().join("file.txt"),
        "<<<<<<< HEAD\nmain content\n=======\nfeature content\n",
    )
    .unwrap();

    let err = ctx.get_merge_sides("file.txt").unwrap_err();

    assert_eq!(err.code, Code::UnclosedConflict);
}

#[test]
fn get_merge_sides_refuses_a_binary_conflict() {
    let ctx = conflicted_binary_file();

    let err = ctx.get_merge_sides("image.png").unwrap_err();

    assert_eq!(err.code, Code::BinaryConflict);
}

#[test]
fn get_merge_sides_refuses_a_conflict_where_one_side_deleted_the_file() {
    let ctx = deleted_on_the_incoming_side();

    let err = ctx.get_merge_sides("file.txt").unwrap_err();

    assert_eq!(err.code, Code::DeleteConflict);
}

#[test]
fn get_merge_sides_refuses_a_conflict_where_the_current_side_deleted_the_file() {
    let ctx = TestContext::builder()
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

    let err = ctx.get_merge_sides("file.txt").unwrap_err();

    assert_eq!(err.code, Code::DeleteConflict);
}
