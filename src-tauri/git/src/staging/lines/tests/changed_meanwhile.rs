//! Another git can write the index after the hunk was found and before Trunk writes it.

use std::fs;

use git2::Repository;

use super::actions::{stage_hunk_while, unstage_hunk_while};
use super::hunks::{staged_hunk, unstaged_hunk};
use super::on_disk::{EXECUTABLE, stage_as_executable, staged_mode, staged_text};
use crate::error::Code;
use crate::git_process;
use crate::staging::stage_paths;
use crate::status::{Change, working_tree};
use crate::test_repo::{commit_files, conflict, file, fixture, stage};

#[test]
fn keeps_other_lines_staged_in_the_file() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\n"))]);
    fs::write(dir.path().join("a"), "one\ntwo\n").unwrap();
    let shown = unstaged_hunk(&repo, "a", 0);
    let other_git = Repository::open(dir.path()).unwrap();

    let staged = stage_hunk_while(
        || stage(&other_git, &[("a", "zero\none\n")]),
        &repo,
        "a",
        &shown,
    );

    assert_eq!(staged, Err(Code::StaleHunk));
    assert_eq!(staged_text(&repo, "a"), "zero\none\n");
}

#[test]
fn keeps_an_untracked_file_staged_whole() {
    let (dir, repo) = fixture();
    fs::write(dir.path().join("new"), "one\n").unwrap();
    let shown = unstaged_hunk(&repo, "new", 0);
    let other_git = Repository::open(dir.path()).unwrap();

    let staged = stage_hunk_while(
        || stage(&other_git, &[("new", "one\ntwo\n")]),
        &repo,
        "new",
        &shown,
    );

    assert_eq!(staged, Err(Code::StaleHunk));
    assert_eq!(staged_text(&repo, "new"), "one\ntwo\n");
}

#[test]
fn keeps_a_file_staged_as_executable() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\n"))]);
    fs::write(dir.path().join("a"), "one\ntwo\n").unwrap();
    let shown = unstaged_hunk(&repo, "a", 0);
    let other_git = Repository::open(dir.path()).unwrap();

    let staged = stage_hunk_while(|| stage_as_executable(&other_git, "a"), &repo, "a", &shown);

    assert_eq!(staged, Err(Code::StaleHunk));
    assert_eq!(staged_mode(&repo, "a"), EXECUTABLE);
}

#[test]
fn keeps_a_file_in_conflict() {
    let (dir, repo) = fixture();
    fs::write(dir.path().join("new"), "one\n").unwrap();
    let shown = unstaged_hunk(&repo, "new", 0);
    let other_git = Repository::open(dir.path()).unwrap();

    let staged = stage_hunk_while(
        || conflict(&other_git, "new", ["base\n", "ours\n", "theirs\n"]),
        &repo,
        "new",
        &shown,
    );

    assert_eq!(staged, Err(Code::FileConflicted));
    assert_eq!(
        working_tree(&repo).unwrap().conflicted,
        [file("new", Change::Conflicted)]
    );
}

#[test]
fn keeps_a_deleted_file_staged_again() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\n"))]);
    fs::remove_file(dir.path().join("a")).unwrap();
    stage_paths(&repo, &["a"], git_process::on_path).unwrap();
    let shown = staged_hunk(&repo, "a", 0);
    let other_git = Repository::open(dir.path()).unwrap();

    let unstaged = unstage_hunk_while(
        || stage(&other_git, &[("a", "again\n")]),
        &repo,
        "a",
        &shown,
    );

    assert_eq!(unstaged, Err(Code::StaleHunk));
    assert_eq!(staged_text(&repo, "a"), "again\n");
}

#[test]
fn staging_a_hunk_keeps_the_other_file_staged() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\n")), ("b", Some("one\n"))]);
    fs::write(dir.path().join("a"), "two\n").unwrap();
    let shown = unstaged_hunk(&repo, "a", 0);
    let other_git = Repository::open(dir.path()).unwrap();

    stage_hunk_while(|| stage(&other_git, &[("b", "two\n")]), &repo, "a", &shown).unwrap();

    assert_eq!(
        ["a", "b"].map(|name| staged_text(&repo, name)),
        ["two\n", "two\n"]
    );
}

#[test]
fn unstaging_a_hunk_keeps_the_other_file_staged() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\n")), ("b", Some("one\n"))]);
    stage(&repo, &[("a", "two\n")]);
    let shown = staged_hunk(&repo, "a", 0);
    let other_git = Repository::open(dir.path()).unwrap();

    unstage_hunk_while(|| stage(&other_git, &[("b", "two\n")]), &repo, "a", &shown).unwrap();

    assert_eq!(
        ["a", "b"].map(|name| staged_text(&repo, name)),
        ["one\n", "two\n"]
    );
}
