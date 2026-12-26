use std::fmt::Write as _;
use std::fs;

use trunk_git::diff::{Hunk, Line, Origin, PatchFile};
use trunk_git::status::working_tree;
use trunk_git::test_repo::{conflict, fixture, stage, stage_link};

use super::{FileDiff, read, text};
use crate::detail::{Changeset, Group};
use crate::fixture::{commit_files, diff_line as line, hunk, stage_unwritten};

fn two_hunks() -> FileDiff {
    FileDiff {
        binary: false,
        hunks: vec![
            hunk(
                "@@ -4,2 +4,2 @@",
                4,
                vec![
                    line(Origin::Context, "four", Some(4), Some(4)),
                    line(Origin::Delete, "old", Some(5), None),
                    line(Origin::Add, "new", None, Some(5)),
                    line(Origin::NoNewline, "", None, None),
                ],
            ),
            hunk(
                "@@ -20 +20 @@",
                20,
                vec![line(Origin::Context, "twenty", Some(20), Some(20))],
            ),
        ],
    }
}

macro_rules! line_at_cases {
        ($($name:ident: $row:expr => $line:expr,)*) => {$(
            #[test]
            fn $name() {
                assert_eq!(two_hunks().new_line_at($row), $line);
            }
        )*};
    }

line_at_cases! {
    a_kept_line_is_at_its_new_number: 1 => Some(4),
    an_added_line_is_at_its_new_number: 3 => Some(5),
    a_hunk_header_is_at_its_first_new_line: 0 => Some(4),
    a_deleted_line_is_at_the_new_line_after_it: 2 => Some(5),
    a_row_with_no_new_line_left_in_its_hunk_is_at_the_next_hunks: 4 => Some(20),
    a_row_past_the_diff_is_at_no_line: 7 => None,
}

#[test]
fn a_commits_file_diff_numbers_each_line_on_the_side_it_belongs_to() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\ntwo\nthree\n"))], "first");
    let second = commit_files(&repo, &[("a", Some("one\n2\nthree\n"))], "second");

    let file = std::sync::Arc::new(PatchFile {
        path: b"a".to_vec(),
        mode: 0o100_644,
    });

    let diff = read(&repo, &Changeset::Commit(second.into()), &"a".into()).unwrap();

    assert_eq!(
        diff,
        FileDiff {
            binary: false,
            hunks: vec![Hunk {
                old_file: Some(std::sync::Arc::clone(&file)),
                new_file: Some(file),
                header: b"@@ -1,3 +1,3 @@\n".to_vec(),
                old_start: 1,
                old_lines: 3,
                new_start: 1,
                new_lines: 3,
                lines: vec![
                    line(Origin::Context, "one", Some(1), Some(1)),
                    line(Origin::Delete, "two", Some(2), None),
                    line(Origin::Add, "2", None, Some(2)),
                    line(Origin::Context, "three", Some(3), Some(3)),
                ],
            }],
        }
    );
}

#[test]
fn a_file_whose_name_is_not_utf_8_shows_its_diff() {
    let (_dir, repo) = fixture();
    stage_unwritten(&repo, b"caf\xe9", "menu\n");
    let file = &working_tree(&repo).unwrap().staged[0];

    let diff = read(&repo, &Changeset::Uncommitted(Group::Staged), &file.path).unwrap();

    assert_eq!(
        diff.hunks[0].lines,
        [line(Origin::Add, "menu", None, Some(1))]
    );
}

#[test]
fn a_renamed_file_shows_only_the_lines_its_move_changed() {
    let (_dir, repo) = fixture();
    let lines = (1..=20).fold(String::new(), |mut lines, n| {
        writeln!(lines, "line {n}").unwrap();
        lines
    });
    commit_files(&repo, &[("old", Some(&lines))], "first");
    let edited = lines.replace("line 20\n", "line twenty\n");
    let moved = commit_files(&repo, &[("old", None), ("new", Some(&edited))], "move");

    let diff = read(&repo, &Changeset::Commit(moved.into()), &"new".into()).unwrap();

    let changed: Vec<&Line> = diff.hunks[0]
        .lines
        .iter()
        .filter(|line| line.origin != Origin::Context)
        .collect();
    assert_eq!(
        changed,
        [
            &line(Origin::Delete, "line 20", Some(20), None),
            &line(Origin::Add, "line twenty", None, Some(20)),
        ]
    );
}

#[test]
fn an_untracked_file_is_all_added_among_the_unstaged_changes() {
    let (dir, repo) = fixture();
    fs::write(dir.path().join("draft"), "a\nb\n").unwrap();

    let diff = read(
        &repo,
        &Changeset::Uncommitted(Group::Unstaged),
        &"draft".into(),
    )
    .unwrap();

    assert_eq!(
        diff.hunks[0].lines,
        [
            line(Origin::Add, "a", None, Some(1)),
            line(Origin::Add, "b", None, Some(2)),
        ]
    );
}

fn changed_on_both_sides() -> (tempfile::TempDir, git2::Repository) {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\n"))], "first");
    stage(&repo, &[("a", "staged\n")]);
    fs::write(dir.path().join("a"), "unstaged\n").unwrap();

    (dir, repo)
}

macro_rules! side_cases {
        ($($name:ident: $changeset:expr => $removed:expr, $added:expr,)*) => {$(
            #[test]
            fn $name() {
                let (_dir, repo) = changed_on_both_sides();

                let diff = read(&repo, &$changeset, &"a".into()).unwrap();

                assert_eq!(
                    diff.hunks[0].lines,
                    [
                        line(Origin::Delete, $removed, Some(1), None),
                        line(Origin::Add, $added, None, Some(1)),
                    ]
                );
            }
        )*};
    }

side_cases! {
    the_unstaged_diff_shows_what_the_working_tree_holds_that_the_index_does_not:
        Changeset::Uncommitted(Group::Unstaged) => "staged", "unstaged",
    the_staged_diff_shows_what_the_index_holds_that_head_does_not:
        Changeset::Uncommitted(Group::Staged) => "one", "staged",
}

#[test]
fn a_file_staged_on_an_unborn_branch_is_all_added() {
    let (_dir, repo) = fixture();
    stage(&repo, &[("a", "one\n")]);

    let diff = read(&repo, &Changeset::Uncommitted(Group::Staged), &"a".into()).unwrap();

    assert_eq!(
        diff.hunks[0].lines,
        [line(Origin::Add, "one", None, Some(1))]
    );
}

#[test]
fn a_staged_diff_whose_head_will_not_read_fails() {
    let (dir, repo) = fixture();
    stage(&repo, &[("a", "one\n")]);
    fs::write(dir.path().join(".git/HEAD"), "ref: refs/heads/a..b\n").unwrap();

    let read = read(&repo, &Changeset::Uncommitted(Group::Staged), &"a".into());

    assert!(read.is_err(), "{read:?}");
}

#[test]
fn a_staged_rename_shows_only_the_lines_its_move_changed() {
    let (dir, repo) = fixture();
    let lines = (1..=20).fold(String::new(), |mut lines, n| {
        writeln!(lines, "line {n}").unwrap();
        lines
    });
    commit_files(&repo, &[("old", Some(&lines))], "first");
    fs::remove_file(dir.path().join("old")).unwrap();
    let mut index = repo.index().unwrap();
    index.remove_path(std::path::Path::new("old")).unwrap();
    index.write().unwrap();
    stage(
        &repo,
        &[("new", &lines.replace("line 20\n", "line twenty\n"))],
    );

    let diff = read(&repo, &Changeset::Uncommitted(Group::Staged), &"new".into()).unwrap();

    let changed: Vec<&Line> = diff.hunks[0]
        .lines
        .iter()
        .filter(|line| line.origin != Origin::Context)
        .collect();
    assert_eq!(
        changed,
        [
            &line(Origin::Delete, "line 20", Some(20), None),
            &line(Origin::Add, "line twenty", None, Some(20)),
        ]
    );
}

#[test]
fn a_file_staged_as_a_link_shows_the_file_removed_then_the_link_added() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\n"))], "first");
    stage_link(&repo, "a", "elsewhere");

    let diff = read(&repo, &Changeset::Uncommitted(Group::Staged), &"a".into()).unwrap();

    let lines: Vec<_> = diff
        .hunks
        .iter()
        .flat_map(|hunk| &hunk.lines)
        .filter(|line| line.origin != Origin::NoNewline)
        .map(|line| (line.origin, text(&line.content)))
        .collect();
    assert_eq!(
        lines,
        [
            (Origin::Delete, "one".into()),
            (Origin::Add, "elsewhere".into())
        ]
    );
}

#[test]
fn a_conflicted_file_shows_its_conflict_against_head() {
    let (_dir, repo) = fixture();
    conflict(&repo, "a", ["base\n", "ours\n", "theirs\n"]);

    let diff = read(
        &repo,
        &Changeset::Uncommitted(Group::Conflicted),
        &"a".into(),
    )
    .unwrap();

    let first_added = diff.hunks[0]
        .lines
        .iter()
        .find(|line| line.origin == Origin::Add);
    assert_eq!(
        first_added.map(|line| text(&line.content)).as_deref(),
        Some("<<<<<<< HEAD")
    );
}

#[test]
fn a_binary_file_is_marked_binary_with_no_hunks() {
    let (dir, repo) = fixture();
    fs::write(dir.path().join("image"), [0_u8, 159, 146, 150, 0, 1]).unwrap();

    let diff = read(
        &repo,
        &Changeset::Uncommitted(Group::Unstaged),
        &"image".into(),
    )
    .unwrap();

    assert_eq!(
        diff,
        FileDiff {
            binary: true,
            hunks: Vec::new(),
        }
    );
}

#[test]
fn a_missing_final_newline_is_noted_on_no_line_of_the_file() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\n"))], "first");
    let second = commit_files(&repo, &[("a", Some("one\ntwo"))], "second");

    let diff = read(&repo, &Changeset::Commit(second.into()), &"a".into()).unwrap();

    assert_eq!(
        diff.hunks[0].lines.last(),
        Some(&Line {
            origin: Origin::NoNewline,
            content: b"\n\\ No newline at end of file\n".to_vec(),
            old_lineno: None,
            new_lineno: None,
        })
    );
}
