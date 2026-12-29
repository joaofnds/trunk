use std::fs;

use crate::line_origin::{Refusal, Version};
use crate::shown_file::test_sides::{commit_beside_head, held, merge, origins, refusal};
use crate::shown_file::{ShownFile, version_of};
use crate::test_repo::{commit_files, conflict, fixture, head_commit, stage};

#[test]
fn holds_a_merged_in_line_by_merge_head() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("1\n2\n3\n4\n5\n6\n"))]);
    let theirs = commit_beside_head(&repo, &[("f", "1\n2\n3\n4\nTHEIRS\n6\n")]);
    commit_files(&repo, &[("f", Some("1\nOURS\n3\n4\n5\n6\n"))]);
    let ours = head_commit(&repo);
    merge(&repo, theirs);

    let found = origins(&repo, ShownFile::WorkingTree, "f");

    assert_eq!(
        found,
        vec![
            held(ours, "f", 1),
            held(ours, "f", 2),
            held(ours, "f", 3),
            held(ours, "f", 4),
            held(theirs, "f", 5),
            held(ours, "f", 6),
        ]
    );
}

#[test]
fn refuses_the_working_tree_of_a_conflicted_path() {
    let (_dir, repo) = fixture();
    conflict(&repo, "f", ["base\n", "ours\n", "theirs\n"]);

    assert_eq!(
        refusal(&repo, ShownFile::WorkingTree, "f"),
        Refusal::Conflicted
    );
}

#[test]
fn refuses_the_index_of_a_conflicted_path() {
    let (_dir, repo) = fixture();
    conflict(&repo, "f", ["base\n", "ours\n", "theirs\n"]);

    assert_eq!(refusal(&repo, ShownFile::Index, "f"), Refusal::Conflicted);
}

#[test]
fn holds_a_merged_in_line_by_merge_head_across_our_rename() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("1\n2\n3\n4\n5\n6\n"))]);
    let theirs = commit_beside_head(&repo, &[("f", "1\n2\n3\n4\nTHEIRS\n6\n")]);
    commit_files(&repo, &[("f", None), ("g", Some("1\n2\n3\n4\n5\n6\n"))]);
    let ours = head_commit(&repo);
    merge(&repo, theirs);

    let found = origins(&repo, ShownFile::Index, "g");

    assert_eq!(
        found,
        vec![
            held(ours, "g", 1),
            held(ours, "g", 2),
            held(ours, "g", 3),
            held(ours, "g", 4),
            held(theirs, "f", 5),
            held(ours, "g", 6),
        ]
    );
}

#[test]
fn holds_each_line_of_an_octopus_merge_by_the_head_that_brought_it() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("a\n"))]);
    let first = commit_beside_head(&repo, &[("f", "a\nb\n")]);
    let second = commit_beside_head(&repo, &[("f", "a\nc\n")]);
    let head = head_commit(&repo);
    stage(&repo, &[("f", "a\nb\nc\n")]);
    fs::write(
        repo.path().join("MERGE_HEAD"),
        format!("{first}\n{second}\n"),
    )
    .unwrap();

    assert_eq!(
        origins(&repo, ShownFile::Index, "f"),
        vec![
            held(head, "f", 1),
            held(first, "f", 2),
            held(second, "f", 2)
        ]
    );
}

#[test]
fn reads_each_merge_head_once() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("a\n"))]);
    let theirs = commit_beside_head(&repo, &[("f", "a\nb\n")]);
    stage(&repo, &[("f", "a\nb\n")]);
    fs::write(
        repo.path().join("MERGE_HEAD"),
        format!("{theirs}\n{theirs}\n"),
    )
    .unwrap();

    let version = version_of(&repo, ShownFile::Index, &"f".into())
        .unwrap()
        .unwrap();

    let Version::Uncommitted(staged) = version else {
        panic!("the index is an uncommitted version");
    };

    assert_eq!(staged.below.len(), 2);
}
