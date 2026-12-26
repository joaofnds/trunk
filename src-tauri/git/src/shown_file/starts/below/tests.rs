use std::path::Path;

use super::*;
#[cfg(unix)]
use crate::shown_file::test_sides::staged_rename_from_latin1;
use crate::shown_file::test_sides::{commit_beside_head, merge, signature};
use crate::test_repo::{commit_files, fixture, head_commit, stage_move, write_file};

fn below(repo: &Repository, shown: ShownFile, path: &str) -> Vec<HistoryStart> {
    commits_below(repo, shown, &path.into()).unwrap()
}

fn at(commit: Oid, path: &[u8]) -> HistoryStart {
    HistoryStart::new(commit, path)
}

#[cfg(unix)]
#[test]
fn names_head_at_the_path_that_is_not_utf8_a_staged_rename_left() {
    let (_dir, repo) = fixture();
    let head = staged_rename_from_latin1(&repo);

    assert_eq!(
        below(&repo, ShownFile::Index, "cafe.txt"),
        [at(head, b"caf\xe9.txt")]
    );
}

#[test]
fn names_nothing_below_a_snapshot_with_no_parent() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("a\n"))]);
    let root = head_commit(&repo);

    assert_eq!(below(&repo, ShownFile::Snapshot(root), "f"), []);
}

#[test]
fn names_a_commit_itself() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("a\n"))]);
    let head = head_commit(&repo);

    assert_eq!(below(&repo, ShownFile::Commit(head), "f"), [at(head, b"f")]);
}

#[test]
fn names_head_at_the_path_of_a_file_removed_from_the_index() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("a\n"))]);
    let head = head_commit(&repo);
    let mut index = repo.index().unwrap();
    index.remove_path(Path::new("f")).unwrap();
    index.write().unwrap();

    assert_eq!(below(&repo, ShownFile::WorkingTree, "f"), [at(head, b"f")]);
}

#[test]
fn names_head_at_the_path_a_staged_rename_left() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("old.txt", Some("1\n2\n3\n4\n5\n"))]);
    let head = head_commit(&repo);
    stage_move(&repo, "old.txt", "new.txt");

    assert_eq!(
        below(&repo, ShownFile::WorkingTree, "new.txt"),
        [at(head, b"old.txt")]
    );
}

#[test]
fn names_each_side_of_a_merge_at_its_own_path() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("1\n2\n3\n4\n5\n6\n"))]);
    let theirs = commit_beside_head(&repo, &[("f", "1\n2\n3\n4\nTHEIRS\n6\n")]);
    commit_files(&repo, &[("f", None), ("g", Some("1\n2\n3\n4\n5\n6\n"))]);
    let ours = head_commit(&repo);
    merge(&repo, theirs);

    assert_eq!(
        below(&repo, ShownFile::Index, "g"),
        [at(ours, b"g"), at(theirs, b"f")]
    );
}

#[test]
fn names_a_stashs_base_at_the_path_its_staged_rename_left() {
    let (_dir, mut repo) = fixture();
    commit_files(&repo, &[("old.txt", Some("1\n2\n3\n4\n5\n"))]);
    let base = head_commit(&repo);
    stage_move(&repo, "old.txt", "new.txt");
    let stash = repo.stash_save(&signature(), "wip", None).unwrap();

    assert_eq!(
        below(&repo, ShownFile::Stash(stash), "new.txt"),
        [at(base, b"old.txt")]
    );
}

#[test]
fn names_nothing_below_a_working_tree_with_no_commit() {
    let (_dir, repo) = fixture();
    write_file(&repo, "f", b"a\n");

    assert_eq!(below(&repo, ShownFile::WorkingTree, "f"), []);
}
