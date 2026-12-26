use super::fixture::{base_of, conflicted_between, read};
use crate::conflict_resolution::{MergeBaseSelection, MergeBaseView, ShownBase};
use crate::error::Code;
use crate::test_repo::TestRepository;
use crate::test_repo::stops::merge_stopped_on_a_conflict;

const BASE: &str = "start\nancestor\nend\n";

fn conflicted_with_markers(markers: &str) -> TestRepository {
    let repository = conflicted_between([BASE, "start\nmain\nend\n", "start\nfeature\nend\n"]);
    repository.write("file.txt", format!("start\n{markers}end\n"));

    repository
}

#[test]
fn has_the_lines_git_wrote_between_the_sides() {
    let repository = conflicted_with_markers(
        "<<<<<<< HEAD\nmain\n||||||| base\nancestor\n=======\nfeature\n>>>>>>> feature\n",
    );

    let base = base_of(&repository, "main", "feature").unwrap();

    assert_eq!(base, MergeBaseView::Conflict("ancestor".to_owned()));
}

#[test]
fn has_the_whole_file_where_git_wrote_no_base() {
    let repository =
        conflicted_with_markers("<<<<<<< HEAD\nmain\n=======\nfeature\n>>>>>>> feature\n");

    let base = base_of(&repository, "main", "feature").unwrap();

    assert_eq!(base, MergeBaseView::File(BASE.to_owned()));
}

#[test]
fn has_the_whole_file_where_the_lines_between_the_sides_are_not_the_bases() {
    let repository = conflicted_with_markers(
        "<<<<<<< HEAD\nmain\n||||||| base\nedited\n=======\nfeature\n>>>>>>> feature\n",
    );

    let base = base_of(&repository, "main", "feature").unwrap();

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
        "start\n<<<<<<< HEAD\nmain\n||||||| base\n=======\nfeature\n>>>>>>> feature\nend\n",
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
        file: "file.txt",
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
