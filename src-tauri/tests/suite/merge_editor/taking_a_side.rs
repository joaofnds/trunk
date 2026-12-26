use crate::common::conflicts::conflicted_file_txt;
use crate::merge_editor::fixtures::conflicts::{
    conflicted_binary_file, deleted_on_the_incoming_side, lose_the_incoming_side,
    record_both_sides_as,
};

#[test]
fn a_text_conflict_can_be_settled_by_either_side() {
    let ctx = conflicted_file_txt();

    assert!(ctx.can_take_sides("file.txt").unwrap());
}

#[test]
fn a_file_with_no_conflict_has_no_side_to_take() {
    let ctx = conflicted_file_txt();

    assert!(!ctx.can_take_sides("absent.txt").unwrap());
}

#[test]
fn a_binary_conflict_has_no_text_to_take() {
    let ctx = conflicted_binary_file();

    assert!(!ctx.can_take_sides("image.png").unwrap());
}

#[test]
fn a_conflict_between_two_links_has_no_text_to_take() {
    let ctx = conflicted_file_txt();
    record_both_sides_as(&ctx, "file.txt", 0o120_000);

    assert!(!ctx.can_take_sides("file.txt").unwrap());
}

#[test]
fn a_file_deleted_on_one_side_has_no_text_to_take() {
    let ctx = deleted_on_the_incoming_side();

    assert!(!ctx.can_take_sides("file.txt").unwrap());
}

#[test]
fn a_side_git_cannot_read_is_an_error() {
    let ctx = conflicted_file_txt();
    lose_the_incoming_side(&ctx, "file.txt");

    ctx.can_take_sides("file.txt").unwrap_err();
}
