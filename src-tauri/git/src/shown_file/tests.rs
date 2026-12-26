mod drawn_lines;

use super::{Limits, version_of, version_within};
use crate::line_origin::{MAX_LINES, MAX_TEXT_BYTES, Refusal};
use crate::shown_file::ShownFile;
use crate::shown_file::test_sides::write;
use crate::test_repo::{commit_files, fixture, stage};

fn bytes(bytes: u64) -> Limits {
    Limits {
        bytes,
        lines: MAX_LINES,
    }
}

fn lines(lines: u32) -> Limits {
    Limits {
        bytes: MAX_TEXT_BYTES,
        lines,
    }
}

#[test]
fn admits_a_version_exactly_at_the_size_cap() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("abc\n"))]);
    write(&repo, "f", b"abc\n");

    assert!(
        version_within(&repo, ShownFile::WorkingTree, "f", bytes(4))
            .unwrap()
            .is_ok()
    );
}

#[test]
fn refuses_an_index_version_over_the_size_cap() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("ab\n"))]);
    stage(&repo, &[("f", "abcd\n")]);

    let refused = version_within(&repo, ShownFile::Index, "f", bytes(4)).unwrap();

    assert_eq!(refused, Err(Refusal::TooLarge));
}

#[test]
fn refuses_a_version_below_the_shown_one_over_the_line_cap() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("a\nb\nc\n"))]);
    write(&repo, "f", b"a\nb\n");

    let refused = version_within(&repo, ShownFile::WorkingTree, "f", lines(2)).unwrap();

    assert_eq!(refused, Err(Refusal::TooLarge));
}

#[test]
fn admits_a_version_exactly_at_the_line_cap() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("a\nb\n"))]);

    let admitted = version_within(&repo, ShownFile::WorkingTree, "f", lines(2)).unwrap();

    assert!(admitted.is_ok());
}

#[test]
fn refuses_a_commit_version_over_the_size_cap() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("abcd\n"))]);

    let refused = version_within(&repo, ShownFile::Head, "f", bytes(4)).unwrap();

    assert_eq!(refused, Err(Refusal::TooLarge));
}

#[test]
fn refuses_a_working_tree_file_over_the_size_cap() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("ab\n"))]);
    write(&repo, "f", b"abcd\n");

    let refused = version_within(&repo, ShownFile::WorkingTree, "f", bytes(4)).unwrap();

    assert_eq!(refused, Err(Refusal::TooLarge));
}

#[test]
fn refuses_a_path_that_is_not_utf8() {
    let (_dir, repo) = fixture();

    let refused = version_of(&repo, ShownFile::Head, &b"caf\xe9.txt"[..].into()).unwrap();

    assert_eq!(refused, Err(Refusal::PathNotUtf8));
}
