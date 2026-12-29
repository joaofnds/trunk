mod drawn_lines;
mod limits;

use super::{version_of, version_within};
use crate::line_origin::Refusal;
use crate::shown_file::ShownFile;
use crate::shown_file::test_sides::staged_rename_from_latin1;
use crate::test_repo::{commit_files, fixture, stage, write_file};
use limits::{bytes, lines};

#[test]
fn admits_a_version_exactly_at_the_size_cap() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("abc\n"))]);
    write_file(&repo, "f", b"abc\n");

    assert!(
        version_within(&repo, ShownFile::WorkingTree, &"f".into(), bytes(4))
            .unwrap()
            .is_ok()
    );
}

#[test]
fn refuses_an_index_version_over_the_size_cap() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("ab\n"))]);
    stage(&repo, &[("f", "abcd\n")]);

    let refused = version_within(&repo, ShownFile::Index, &"f".into(), bytes(4)).unwrap();

    assert_eq!(refused, Err(Refusal::TooLarge));
}

#[test]
fn refuses_a_version_below_the_shown_one_over_the_line_cap() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("a\nb\nc\n"))]);
    write_file(&repo, "f", b"a\nb\n");

    let refused = version_within(&repo, ShownFile::WorkingTree, &"f".into(), lines(2)).unwrap();

    assert_eq!(refused, Err(Refusal::TooLarge));
}

#[test]
fn admits_a_version_exactly_at_the_line_cap() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("a\nb\n"))]);

    let admitted = version_within(&repo, ShownFile::WorkingTree, &"f".into(), lines(2)).unwrap();

    assert!(admitted.is_ok());
}

#[test]
fn refuses_a_commit_version_over_the_size_cap() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("abcd\n"))]);

    let refused = version_within(&repo, ShownFile::Head, &"f".into(), bytes(4)).unwrap();

    assert_eq!(refused, Err(Refusal::TooLarge));
}

#[test]
fn refuses_a_working_tree_file_over_the_size_cap() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("ab\n"))]);
    write_file(&repo, "f", b"abcd\n");

    let refused = version_within(&repo, ShownFile::WorkingTree, &"f".into(), bytes(4)).unwrap();

    assert_eq!(refused, Err(Refusal::TooLarge));
}

#[test]
fn admits_a_path_that_is_not_utf8() {
    let (_dir, repo) = fixture();
    staged_rename_from_latin1(&repo);

    let version = version_of(&repo, ShownFile::Head, &b"caf\xe9.txt"[..].into()).unwrap();

    assert!(version.is_ok());
}
