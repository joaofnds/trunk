use super::fixture::{base_of, conflicted_between, read};
use crate::conflict_resolution::MergeBaseView;
use crate::conflicted_file::MergeRegion;
use crate::test_lines::lines;
use crate::test_repo::TestRepository;

const ONE_LINE: [&str; 3] = ["base\n", "ours\n", "theirs\n"];

/// Leaves `text` in the working tree as git checks it out under `core.autocrlf`.
fn checked_out_as(versions: [&str; 3], text: &str) -> TestRepository {
    let repository = conflicted_between(versions);
    repository.write("file.txt", text.replace('\n', "\r\n"));

    repository
}

#[test]
fn keep_the_lines_around_a_conflict_beside_what_git_merged() {
    let repository = checked_out_as(
        [
            "one\ntwo\nthree\nbase\nfour\n",
            "one\nthree\nours\nfour\nfive\n",
            "zero\none\ntwo\nthree\ntheirs\nfour\n",
        ],
        "zero\none\nthree\n<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> feature\nfour\nfive\n",
    );

    let sides = read(&repository, "file.txt").unwrap();

    assert_eq!(
        sides.regions,
        [
            MergeRegion::Merged {
                ours_lines: lines("one\r\nthree\r"),
                theirs_lines: lines("zero\r\none\r\ntwo\r\nthree\r"),
                merged_lines: lines("zero\r\none\r\nthree\r"),
            },
            MergeRegion::Conflict {
                ours_lines: lines("ours\r"),
                theirs_lines: lines("theirs\r"),
            },
            MergeRegion::Merged {
                ours_lines: lines("four\r\nfive\r\n"),
                theirs_lines: lines("four\r\n"),
                merged_lines: lines("four\r\nfive\r\n"),
            },
        ]
    );
}

/// Git ends its closing marker with a line ending whatever the sides end with, so the
/// carriage return in it is no part of a side that has no final newline.
#[test]
fn are_no_part_of_a_side_without_a_final_newline() {
    let repository = checked_out_as(
        ["base", "ours", "theirs\n"],
        "<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> feature\n",
    );

    let sides = read(&repository, "file.txt").unwrap();

    assert_eq!(
        sides.regions,
        [MergeRegion::Conflict {
            ours_lines: lines("ours"),
            theirs_lines: lines("theirs\r\n"),
        }]
    );
}

#[test]
fn do_not_hide_the_conflict_in_a_file_git_did_not_merge() {
    let repository = checked_out_as(ONE_LINE, "ours\n");
    repository.write(".gitattributes", "file.txt -merge\n");

    let sides = read(&repository, "file.txt").unwrap();

    assert_eq!(
        sides.regions[0],
        MergeRegion::Conflict {
            ours_lines: lines("ours\r"),
            theirs_lines: lines("theirs\r"),
        }
    );
}

#[test]
fn leave_the_label_of_a_side_shown_whole() {
    let repository = checked_out_as(
        ONE_LINE,
        "<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> feature\n",
    );

    let sides = read(&repository, "file.txt").unwrap();

    assert_eq!(sides.current_label.as_deref(), Some("main"));
}

#[test]
fn leave_the_base_git_wrote_between_the_sides() {
    let repository = checked_out_as(
        ONE_LINE,
        "<<<<<<< HEAD\nours\n||||||| base\nbase\n=======\ntheirs\n>>>>>>> feature\n",
    );

    let base = base_of(&repository, "ours\r", "theirs\r").unwrap();

    assert_eq!(base, MergeBaseView::Conflict("base\r".to_owned()));
}
