//! The view moves on from a file only once nothing is left of its change, so what an
//! action reports counts the changes the view hides.

use std::fs;

use git2::Repository;
use tempfile::TempDir;

use super::actions::{
    discard_hunk_shown_with, stage_hunk, stage_hunk_shown_with, unstage_hunk, unstage_these_lines,
};
use super::hunks::{ignoring_whitespace, staged_hunk, unstaged_hunk, unstaged_hunk_shown_with};
use super::on_disk::write_executable;
use crate::git_process::on_path;
use crate::staging::{LineActionOutcome, stage_paths};
use crate::test_lines::numbered;
use crate::test_repo::{commit_files, fixture, stage, stage_move};

const NOTHING: LineActionOutcome = LineActionOutcome {
    file_still_changed: false,
};

const SOMETHING: LineActionOutcome = LineActionOutcome {
    file_still_changed: true,
};

fn edited(content: &str) -> (TempDir, Repository) {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some(&numbered(&[])))]);
    fs::write(dir.path().join("a"), content).unwrap();

    (dir, repo)
}

fn rewritten_beside_a_line_with_spaces_added() -> String {
    numbered(&[10]).replace("line 25\n", "line 25   \n")
}

fn made_executable_and_rewritten() -> (TempDir, Repository) {
    let (dir, repo) = edited(&numbered(&[]));
    write_executable(dir.path(), "a", &numbered(&[10]));

    (dir, repo)
}

#[test]
fn nothing_once_the_only_hunk_is_staged() {
    let (_dir, repo) = edited(&numbered(&[10]));
    let only = unstaged_hunk(&repo, "a", 0);

    let left = stage_hunk(&repo, "a", &only);

    assert_eq!(left, Ok(NOTHING));
}

#[test]
fn something_while_another_hunk_is_unstaged() {
    let (_dir, repo) = edited(&numbered(&[2, 29]));
    let first = unstaged_hunk(&repo, "a", 0);

    let left = stage_hunk(&repo, "a", &first);

    assert_eq!(left, Ok(SOMETHING));
}

#[test]
fn something_while_the_view_hides_an_unstaged_whitespace_change() {
    let (_dir, repo) = edited(&rewritten_beside_a_line_with_spaces_added());
    let shown = unstaged_hunk_shown_with(&ignoring_whitespace(), &repo, "a", 0);

    let left = stage_hunk_shown_with(&ignoring_whitespace(), &repo, "a", &shown);

    assert_eq!(left, Ok(SOMETHING));
}

#[test]
fn something_while_the_mode_change_is_unstaged() {
    let (_dir, repo) = made_executable_and_rewritten();
    let only = unstaged_hunk(&repo, "a", 0);

    let left = stage_hunk(&repo, "a", &only);

    assert_eq!(left, Ok(SOMETHING));
}

#[test]
fn something_once_a_discard_leaves_the_whitespace_change_the_view_hides() {
    let (_dir, repo) = edited(&rewritten_beside_a_line_with_spaces_added());
    let shown = unstaged_hunk_shown_with(&ignoring_whitespace(), &repo, "a", 0);

    let left = discard_hunk_shown_with(&ignoring_whitespace(), &repo, "a", &shown);

    assert_eq!(left, Ok(SOMETHING));
}

mod of_what_was_staged {
    use super::*;

    #[test]
    fn nothing_once_the_only_hunk_is_unstaged() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("one\n"))]);
        stage(&repo, &[("a", "two\n")]);
        let only = staged_hunk(&repo, "a", 0);

        let left = unstage_hunk(&repo, "a", &only);

        assert_eq!(left, Ok(NOTHING));
    }

    #[test]
    fn nothing_beside_another_file_still_staged() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("one\n")), ("b", Some("one\n"))]);
        stage(&repo, &[("a", "two\n"), ("b", "two\n")]);
        let only = staged_hunk(&repo, "a", 0);

        let left = unstage_hunk(&repo, "a", &only);

        assert_eq!(left, Ok(NOTHING));
    }

    #[test]
    fn nothing_beside_a_staged_file_the_name_would_match_as_a_pattern() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("a[1]", Some("one\n")), ("a1", Some("one\n"))]);
        stage(&repo, &[("a[1]", "two\n"), ("a1", "two\n")]);
        let only = staged_hunk(&repo, "a[1]", 0);

        let left = unstage_hunk(&repo, "a[1]", &only);

        assert_eq!(left, Ok(NOTHING));
    }

    #[test]
    fn something_while_the_mode_change_is_staged() {
        let (_dir, repo) = made_executable_and_rewritten();
        stage_paths(&repo, &["a"], on_path).unwrap();
        let only = staged_hunk(&repo, "a", 0);

        let left = unstage_hunk(&repo, "a", &only);

        assert_eq!(left, Ok(SOMETHING));
    }

    #[test]
    fn nothing_once_a_rename_is_unstaged_with_its_only_hunk() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("util", Some(&numbered(&[])))]);
        stage_move(&repo, "util", "math-util");
        stage(&repo, &[("math-util", &numbered(&[7]))]);
        let only = staged_hunk(&repo, "math-util", 0);

        let left = unstage_hunk(&repo, "math-util", &only);

        assert_eq!(left, Ok(NOTHING));
    }

    #[test]
    fn something_while_a_file_with_no_commit_behind_it_keeps_a_line_staged() {
        let (_dir, repo) = fixture();
        stage(&repo, &[("new", "one\ntwo\n")]);
        let only = staged_hunk(&repo, "new", 0);

        let left = unstage_these_lines(&repo, "new", &only, &["+one\n"]);

        assert_eq!(left, Ok(SOMETHING));
    }
}
