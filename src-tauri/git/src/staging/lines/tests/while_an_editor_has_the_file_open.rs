use std::fs;

use super::hunks::{discard_hunk, unstaged_hunk};
use crate::diff::DiffRequestOptions;
use crate::error::Code;
use crate::staging::{LineSelection, discard_lines};
use crate::test_repo::{OpenEditor, code, commit_files, fixture};

#[test]
fn discarding_a_hunk_keeps_it_and_the_editors_next_save() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\n"))]);
    let file = dir.path().join("a");
    fs::write(&file, "one\nedited\n").unwrap();
    let shown = unstaged_hunk(&repo, "a", 0);
    let editor = OpenEditor::on(&file);

    let discarded = discard_hunk(&repo, "a", &shown);

    editor.save_again();
    assert_eq!(discarded, Err(Code::LineApplyFailed));
    assert_eq!(
        fs::read_to_string(file).unwrap(),
        "one\nedited\nsaved again\n"
    );
}

#[test]
fn discarding_all_of_an_untracked_file_keeps_it_and_the_editors_next_save() {
    let (dir, repo) = fixture();
    let file = dir.path().join("draft");
    fs::write(&file, "new\n").unwrap();
    let shown = unstaged_hunk(&repo, "draft", 0);
    let editor = OpenEditor::on(&file);

    let discarded = discard_hunk(&repo, "draft", &shown);

    editor.save_again();
    assert_eq!(discarded, Err(Code::LineApplyFailed));
    assert_eq!(fs::read_to_string(file).unwrap(), "new\nsaved again\n");
}

#[test]
fn discarding_one_line_keeps_it_and_the_editors_next_save() {
    let (dir, repo) = fixture();
    let file = dir.path().join("draft");
    fs::write(&file, "new\nother\n").unwrap();
    let shown = unstaged_hunk(&repo, "draft", 0);
    let editor = OpenEditor::on(&file);

    let discarded = code(discard_lines(
        &repo,
        b"draft",
        |hunk| hunk.is_shown_as(&shown),
        LineSelection::Lines(&[0]),
        &DiffRequestOptions::default(),
    ));

    editor.save_again();
    assert_eq!(discarded, Err(Code::LineApplyFailed));
    assert_eq!(
        fs::read_to_string(file).unwrap(),
        "new\nother\nsaved again\n"
    );
}
