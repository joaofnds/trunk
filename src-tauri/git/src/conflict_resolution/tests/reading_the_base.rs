mod conflict_markers;

use super::fixture::{base_of, conflicted_between, read};
use crate::conflict_resolution::{MergeBaseSelection, MergeBaseView, ShownBase};
use crate::error::Code;
use crate::test_repo::stops::merge_stopped_on_a_conflict;
use conflict_markers::conflicted_with_markers;

const BASE: &str = "start\nancestor\nend\n";

#[test]
fn has_the_lines_git_wrote_between_the_sides() {
    let repository = conflicted_with_markers(
        "<<<<<<< HEAD\nmain\n||||||| base\nancestor\n=======\nfeature\n>>>>>>> feature\n",
    );

    let base = base_of(&repository, "main", "feature").unwrap();

    assert_eq!(base, MergeBaseView::Conflict("ancestor".to_owned()));
}

#[test]
fn has_the_conflicts_lines_where_git_wrote_no_base() {
    let repository =
        conflicted_with_markers("<<<<<<< HEAD\nmain\n=======\nfeature\n>>>>>>> feature\n");

    let base = base_of(&repository, "main", "feature").unwrap();

    assert_eq!(base, MergeBaseView::Conflict("ancestor".to_owned()));
}

#[test]
fn has_the_bases_own_lines_where_the_file_marks_others_as_its() {
    let repository = conflicted_with_markers(
        "<<<<<<< HEAD\nmain\n||||||| base\nedited\n=======\nfeature\n>>>>>>> feature\n",
    );

    let base = base_of(&repository, "main", "feature").unwrap();

    assert_eq!(base, MergeBaseView::Conflict("ancestor".to_owned()));
}

#[test]
fn has_the_whole_file_once_the_current_side_of_the_conflict_was_edited() {
    let repository =
        conflicted_with_markers("<<<<<<< HEAD\nmain\n=======\nfeature\n>>>>>>> feature\n");

    let base = base_of(&repository, "main, before an edit", "feature").unwrap();

    assert_eq!(base, MergeBaseView::File(BASE.to_owned()));
}

#[test]
fn has_the_whole_file_once_the_incoming_side_of_the_conflict_was_edited() {
    let repository =
        conflicted_with_markers("<<<<<<< HEAD\nmain\n=======\nfeature\n>>>>>>> feature\n");

    let base = base_of(&repository, "main", "feature, before an edit").unwrap();

    assert_eq!(base, MergeBaseView::File(BASE.to_owned()));
}

#[test]
fn is_empty_where_both_sides_added_the_lines() {
    let repository = conflicted_between([
        "start\nend\n",
        "start\nmain\nend\n",
        "start\nfeature\nend\n",
    ]);
    repository.write(
        "file.txt",
        "start\n<<<<<<< HEAD\nmain\n=======\nfeature\n>>>>>>> feature\nend\n",
    );

    let base = base_of(&repository, "main", "feature").unwrap();

    assert_eq!(base, MergeBaseView::Empty);
}

#[test]
fn is_refused_where_it_is_binary() {
    let repository = conflicted_between(["base\0", "ours", "theirs"]);

    let refused = base_of(&repository, "ours", "theirs").unwrap_err();

    assert_eq!(refused.code, Code::BaseUnavailable);
}

#[test]
fn is_refused_where_the_editor_shows_another() {
    let repository = merge_stopped_on_a_conflict();
    let before = read(&conflicted_between(["other", "ours", "theirs"]), "file.txt").unwrap();
    let shown = ShownBase {
        file: &"file.txt".into(),
        blob: before.base_oid.unwrap(),
    };
    let selection = MergeBaseSelection {
        ordinal: 0,
        ours: Vec::new(),
        theirs: Vec::new(),
    };

    let refused = MergeBaseView::read(&repository.repo(), shown, &selection).unwrap_err();

    assert_eq!(refused.code, Code::BaseUnavailable);
}
