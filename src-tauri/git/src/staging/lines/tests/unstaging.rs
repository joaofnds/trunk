use std::fs;

use super::actions::{unstage_hunk, unstage_hunk_shown_with, unstage_these_lines};
use super::hunks::{ignoring_whitespace, staged_hunk, staged_hunk_shown_with};
use super::on_disk::{EXECUTABLE, index_paths, staged_mode, staged_text, write_executable};
use crate::diff::DiffRequestOptions;
use crate::error::Code;
use crate::git_process;
use crate::shown_hunk::ShownHunk;
use crate::staging::{LineSelection, stage_paths, unstage_lines, unstage_paths};
use crate::test_lines::numbered;
use crate::test_repo::{commit_files, fixture, stage, stage_move};

#[test]
fn unstaging_a_hunk_unstages_its_lines_alone() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some(&numbered(&[])))]);
    fs::write(dir.path().join("a"), numbered(&[2, 29])).unwrap();
    stage_paths(&repo, &["a"], git_process::on_path).unwrap();
    let first = staged_hunk(&repo, "a", 0);

    unstage_hunk(&repo, "a", &first).unwrap();

    assert_eq!(staged_text(&repo, "a"), numbered(&[29]));
}

#[test]
fn unstaging_one_line_of_a_hunk_unstages_that_line_alone() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\ntwo\n"))]);
    fs::write(dir.path().join("a"), "one\ntwo\nthree\nfour\n").unwrap();
    stage_paths(&repo, &["a"], git_process::on_path).unwrap();
    let only = staged_hunk(&repo, "a", 0);

    unstage_these_lines(&repo, "a", &only, &["+four\n"]).unwrap();

    assert_eq!(staged_text(&repo, "a"), "one\ntwo\nthree\n");
}

#[test]
fn unstaging_one_line_of_a_staged_new_file_keeps_the_others_staged() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))]);
    stage(&repo, &[("new", "one\ntwo\n")]);
    let only = staged_hunk(&repo, "new", 0);

    unstage_these_lines(&repo, "new", &only, &["+one\n"]).unwrap();

    assert_eq!(staged_text(&repo, "new"), "two\n");
}

#[test]
fn unstaging_a_hunk_beside_a_line_whose_spacing_changed_keeps_the_staged_spacing() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("a", Some(&numbered(&[])))]);
    let respaced = |text: String| text.replace("line 20\n", "line 20   \n");
    stage(&repo, &[("a", &respaced(numbered(&[21])))]);
    let shown = staged_hunk_shown_with(&ignoring_whitespace(), &repo, "a", 0);

    unstage_hunk_shown_with(&ignoring_whitespace(), &repo, "a", &shown).unwrap();

    assert_eq!(staged_text(&repo, "a"), respaced(numbered(&[])));
}

#[test]
fn unstaging_a_line_added_after_an_unterminated_last_line_keeps_that_line_terminated() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\ntwo"))]);
    fs::write(dir.path().join("a"), "one\ntwo\nthree\n").unwrap();
    stage_paths(&repo, &["a"], git_process::on_path).unwrap();
    let only = staged_hunk(&repo, "a", 0);

    unstage_these_lines(&repo, "a", &only, &["+three\n"]).unwrap();

    assert_eq!(staged_text(&repo, "a"), "one\ntwo\n");
}

#[test]
fn unstaging_the_deletion_of_an_unterminated_last_line_above_a_kept_line_ends_it() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\ntwo"))]);
    stage(&repo, &[("a", "one\nTWO\n")]);
    let only = staged_hunk(&repo, "a", 0);

    unstage_these_lines(&repo, "a", &only, &["-two"]).unwrap();

    assert_eq!(staged_text(&repo, "a"), "one\ntwo\nTWO\n");
}

#[test]
fn unstaging_a_hunk_of_a_file_unstaged_since_shown_refuses_it() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("hello\n"))]);
    fs::write(dir.path().join("a"), "changed\n").unwrap();
    stage_paths(&repo, &["a"], git_process::on_path).unwrap();
    let shown = staged_hunk(&repo, "a", 0);
    unstage_paths(&repo, &["a"]).unwrap();

    let refused = unstage_hunk(&repo, "a", &shown);

    assert_eq!(
        (refused, staged_text(&repo, "a")),
        (Err(Code::StaleHunk), "hello\n".to_owned())
    );
}

#[test]
fn unstaging_a_hunk_after_a_line_was_staged_above_it_unstages_that_hunk() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some(&numbered(&[])))]);
    fs::write(dir.path().join("a"), numbered(&[10, 25])).unwrap();
    stage_paths(&repo, &["a"], git_process::on_path).unwrap();
    let second = staged_hunk(&repo, "a", 1);
    let inserted = format!("inserted\n{}", numbered(&[10, 25]));
    fs::write(dir.path().join("a"), &inserted).unwrap();
    stage_paths(&repo, &["a"], git_process::on_path).unwrap();

    unstage_hunk(&repo, "a", &second).unwrap();

    assert_eq!(
        staged_text(&repo, "a"),
        format!("inserted\n{}", numbered(&[10]))
    );
}

#[test]
fn an_edit_shown_before_a_rename_cannot_unstage_the_move() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("util", Some(&numbered(&[])))]);
    stage(&repo, &[("util", &numbered(&[7]))]);
    let shown = staged_hunk(&repo, "util", 0);
    stage_move(&repo, "util", "math-util");

    let refused = unstage_hunk(&repo, "util", &shown);

    assert_eq!(refused, Err(Code::StaleHunk));
    assert_eq!(index_paths(&repo), ["math-util"]);
    assert_eq!(staged_text(&repo, "math-util"), numbered(&[7]));
}

#[test]
fn reversing_a_rename_cannot_unstage_an_unrelated_child() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("item", Some(&numbered(&[])))]);
    stage_move(&repo, "item", "moved");
    stage(&repo, &[("moved", &numbered(&[7]))]);
    fs::create_dir(dir.path().join("item")).unwrap();
    stage(&repo, &[("item/nested", "keep me\n")]);
    let shown = staged_hunk(&repo, "moved", 0);

    let refused = unstage_hunk(&repo, "moved", &shown);

    assert_eq!(refused, Err(Code::IndexConflict));
    assert_eq!(index_paths(&repo), ["item/nested", "moved"]);
}

macro_rules! empty_selection_cases {
        ($($name:ident: $indices:expr,)*) => {$(
            #[test]
            fn $name() {
                let (_dir, repo) = fixture();
                commit_files(&repo, &[("util", Some(&numbered(&[])))]);
                stage_move(&repo, "util", "math-util");
                stage(&repo, &[("math-util", &numbered(&[7]))]);
                let shown = staged_hunk(&repo, "math-util", 0);

                unstage_lines(
                    &repo,
                    b"math-util",
                    |hunk| ShownHunk::of(&shown).matches(hunk),
                    LineSelection::Lines(&$indices),
                    &DiffRequestOptions::default(),
                )
                .unwrap();

                assert_eq!(index_paths(&repo), ["math-util"]);
                assert_eq!(staged_text(&repo, "math-util"), numbered(&[7]));
            }
        )*};
    }

empty_selection_cases! {
    unstaging_no_lines_leaves_a_rename_staged: [],
    unstaging_only_context_leaves_a_rename_staged: [0],
    unstaging_a_missing_line_leaves_a_rename_staged: [u32::MAX],
}

macro_rules! staged_rename_cases {
        ($($name:ident: $from:literal -> $to:literal beside $beside:expr, leaves $left:expr,)*) => {$(
            #[test]
            fn $name() {
                let (dir, repo) = fixture();
                let beside: &[&str] = &$beside;
                let mut committed: Vec<_> =
                    beside.iter().map(|&name| (name, Some("beside\n"))).collect();
                let original = numbered(&[]);
                committed.push(($from, Some(&original)));
                commit_files(&repo, &committed);
                stage_move(&repo, $from, $to);
                stage(&repo, &[($to, &numbered(&[7]))]);
                let only = staged_hunk(&repo, $to, 0);

                unstage_hunk(&repo, $to, &only).unwrap();

                let left = $left.map(String::from).to_vec();
                assert_eq!((index_paths(&repo), dir.path().join($to).exists()), (left, true));
            }
        )*};
    }

staged_rename_cases! {
    unstaging_the_hunk_of_a_staged_rename_puts_back_the_file_it_came_from:
        "util" -> "math-util" beside [], leaves ["util"],
    unstaging_the_hunk_of_a_rename_between_paths_with_spaces_puts_back_the_old_path:
        "util file" -> "math util" beside [], leaves ["util file"],
    unstaging_the_hunk_of_a_rename_to_a_quoted_name_leaves_the_other_files_staged:
        "util" -> "\"x\"" beside ["x"], leaves ["util", "x"],
}

#[test]
fn unstaging_one_line_of_a_staged_rename_puts_back_the_file_it_came_from_without_that_line() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("util", Some(&numbered(&[])))]);
    stage_move(&repo, "util", "math-util");
    stage(&repo, &[("math-util", &numbered(&[7]))]);
    let only = staged_hunk(&repo, "math-util", 0);

    unstage_these_lines(&repo, "math-util", &only, &["+line 7 rewritten\n"]).unwrap();

    assert_eq!(index_paths(&repo), ["util"]);
    assert_eq!(
        staged_text(&repo, "util"),
        numbered(&[]).replace("line 7\n", "")
    );
}

#[test]
fn unstaging_a_hunk_of_an_executable_keeps_it_executable() {
    let (dir, repo) = fixture();
    write_executable(dir.path(), "run", "one\n");
    commit_files(&repo, &[("run", Some("one\n"))]);
    fs::write(dir.path().join("run"), "one\ntwo\n").unwrap();
    stage_paths(&repo, &["run"], git_process::on_path).unwrap();
    let only = staged_hunk(&repo, "run", 0);

    unstage_hunk(&repo, "run", &only).unwrap();

    assert_eq!(staged_mode(&repo, "run"), EXECUTABLE);
}

#[test]
fn unstaging_the_hunk_of_a_staged_new_file_leaves_it_untracked() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))]);
    stage(&repo, &[("new", "one\ntwo\n")]);
    let only = staged_hunk(&repo, "new", 0);

    unstage_hunk(&repo, "new", &only).unwrap();

    assert_eq!(
        (index_paths(&repo), dir.path().join("new").exists()),
        (vec!["a".to_owned()], true)
    );
}

#[test]
fn unstaging_the_hunk_of_a_staged_deletion_stages_the_file_again() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\ntwo\n"))]);
    fs::remove_file(dir.path().join("a")).unwrap();
    stage_paths(&repo, &["a"], git_process::on_path).unwrap();
    let only = staged_hunk(&repo, "a", 0);

    unstage_hunk(&repo, "a", &only).unwrap();

    assert_eq!(staged_text(&repo, "a"), "one\ntwo\n");
}

#[test]
fn unstaging_a_hunk_that_rewrites_an_unterminated_last_line_unstages_it() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\ntwo"))]);
    fs::write(dir.path().join("a"), "one\nTWO").unwrap();
    stage_paths(&repo, &["a"], git_process::on_path).unwrap();
    let only = staged_hunk(&repo, "a", 0);

    unstage_hunk(&repo, "a", &only).unwrap();

    assert_eq!(staged_text(&repo, "a"), "one\ntwo");
}
