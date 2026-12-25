use trunk_git::error::Code;

use crate::common::conflicts::conflicted_file_txt;
use crate::common::context::TestContext;
use crate::fixtures::conflicts::{
    conflicted_binary_file, deleted_on_the_incoming_side, record_both_sides_as,
};

/// Read as empty, a file missing from the working tree would show no conflicts, and
/// saving it would stage an empty file over both sides.
#[test]
fn get_merge_sides_refuses_a_file_missing_from_the_working_tree() {
    let ctx = conflicted_file_txt();
    std::fs::remove_file(ctx.repo_path().join("file.txt")).unwrap();

    let err = ctx.get_merge_sides("file.txt").unwrap_err();

    assert_eq!(err.code, Code::MissingFile);
}

/// A link conflict leaves the link itself in the working tree, so reading the path
/// would show, and saving it would overwrite, whatever the link points at.
#[test]
fn get_merge_sides_refuses_a_conflict_between_two_links() {
    let ctx = conflicted_file_txt();
    record_both_sides_as(&ctx, "file.txt", 0o120_000);

    let err = ctx.get_merge_sides("file.txt").unwrap_err();

    assert_eq!(err.code, Code::LinkConflict);
}

/// A link standing where the conflicted file should be would show a file from
/// outside the repository as the merge.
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

/// Read lossily, the replacement characters would be saved over the file.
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

/// Read as text, a conflict that never closes would be saved and staged with its
/// markers in it.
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

/// A PNG carries no text sides. Reading it through `String::from_utf8_lossy`
/// replaces every invalid byte with U+FFFD, and saving that back writes the
/// replacement characters over the file with both original sides already gone.
#[test]
fn get_merge_sides_refuses_a_binary_conflict() {
    let ctx = conflicted_binary_file();

    let err = ctx.get_merge_sides("image.png").unwrap_err();

    assert_eq!(err.code, Code::BinaryConflict);
}

/// A side that deleted the file has no blob. Read as empty text, taking that side
/// saved an empty file and staged it, so the merge kept a file the side removed.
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
