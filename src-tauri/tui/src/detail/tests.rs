use std::fs;

use trunk_git::status::Change;
use trunk_git::test_repo::{conflict, fixture, replace_with_a_link, stage, stage_link, stage_move};

use super::{
    ChangedFile, Changes, Detail, RepoPath, Selection, Uncommitted, commit, read, uncommitted,
};
use crate::fixture::commit_files;

fn file(path: &str, change: Change) -> ChangedFile {
    ChangedFile {
        path: path.into(),
        old_path: None,
        change,
    }
}

#[test]
fn a_path_that_is_not_utf_8_reads_with_a_replacement_character() {
    assert_eq!(RepoPath::from(&b"caf\xe9"[..]).to_string(), "caf\u{fffd}");
}

#[test]
fn a_commit_lists_the_files_it_changed_against_its_first_parent_with_line_counts() {
    let (_dir, repo) = fixture();
    commit_files(
        &repo,
        &[("kept", Some("1\n")), ("gone", Some("x\n"))],
        "first",
    );
    let second = commit_files(
        &repo,
        &[
            ("kept", Some("1\n2\n3\n")),
            ("new", Some("n\n")),
            ("gone", None),
        ],
        "second",
    );

    let (_, changes) = commit(&repo, second.into()).unwrap();

    assert_eq!(
        changes,
        Changes {
            files: vec![
                file("gone", Change::Deleted),
                file("kept", Change::Modified),
                file("new", Change::New),
            ],
            insertions: 3,
            deletions: 1,
        }
    );
}

#[test]
fn a_commit_that_turned_a_file_into_a_link_lists_it_once_as_a_typechange() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))], "first");
    stage_link(&repo, "a", "elsewhere");
    let second = commit_files(&repo, &[], "second");

    let (_, changes) = commit(&repo, second.into()).unwrap();

    assert_eq!(changes.files, [file("a", Change::Typechange)]);
}

#[test]
fn a_root_commit_lists_its_files_as_added() {
    let (_dir, repo) = fixture();
    let root = commit_files(&repo, &[("a", Some("1\n"))], "root");

    let (_, changes) = commit(&repo, root.into()).unwrap();

    assert_eq!(changes.files, [file("a", Change::New)]);
}

#[test]
fn a_renamed_file_is_listed_once_naming_both_paths() {
    let (_dir, repo) = fixture();
    let contents = "the same lines\n".repeat(20);
    commit_files(&repo, &[("old", Some(&contents))], "first");
    let moved = commit_files(&repo, &[("old", None), ("new", Some(&contents))], "move");

    let (_, changes) = commit(&repo, moved.into()).unwrap();

    assert_eq!(
        changes.files,
        [ChangedFile {
            path: "new".into(),
            old_path: Some("old".into()),
            change: Change::Renamed,
        }]
    );
}

#[test]
fn uncommitted_changes_list_each_file_on_the_side_it_changed_on() {
    let (dir, repo) = fixture();
    commit_files(
        &repo,
        &[
            ("both", Some("1\n")),
            ("edited", Some("1\n")),
            ("staged", Some("1\n")),
        ],
        "first",
    );
    stage(&repo, &[("both", "2\n"), ("staged", "2\n")]);
    fs::write(dir.path().join("both"), "3\n").unwrap();
    fs::write(dir.path().join("edited"), "2\n").unwrap();
    fs::write(dir.path().join("untracked"), "u\n").unwrap();

    let uncommitted = uncommitted(&repo).unwrap();

    assert_eq!(
        uncommitted,
        Uncommitted {
            conflicted: Vec::new(),
            unstaged: vec![
                file("both", Change::Modified),
                file("edited", Change::Modified),
                file("untracked", Change::New),
            ],
            staged: vec![
                file("both", Change::Modified),
                file("staged", Change::Modified)
            ],
        }
    );
}

#[test]
fn a_file_replaced_by_a_link_is_listed_as_a_typechange() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))], "first");
    replace_with_a_link(&repo, "a", "elsewhere");

    let uncommitted = uncommitted(&repo).unwrap();

    assert_eq!(uncommitted.unstaged, [file("a", Change::Typechange)]);
}

#[test]
fn a_staged_rename_is_listed_once_among_the_staged_files_naming_both_paths() {
    let (_dir, repo) = fixture();
    let contents = "the same lines\n".repeat(20);
    commit_files(&repo, &[("old", Some(&contents))], "first");
    stage_move(&repo, "old", "new");

    let uncommitted = uncommitted(&repo).unwrap();

    assert_eq!(
        uncommitted.staged,
        [ChangedFile {
            path: "new".into(),
            old_path: Some("old".into()),
            change: Change::Renamed,
        }]
    );
}

#[test]
fn a_conflicted_file_is_listed_only_among_the_conflicts() {
    let (_dir, repo) = fixture();
    conflict(&repo, "a", ["base\n", "ours\n", "theirs\n"]);

    let uncommitted = uncommitted(&repo).unwrap();

    assert_eq!(
        uncommitted,
        Uncommitted {
            conflicted: vec![file("a", Change::Conflicted)],
            ..Uncommitted::default()
        }
    );
}

#[test]
fn reading_the_wip_row_reads_the_uncommitted_changes() {
    let (dir, repo) = fixture();
    fs::write(dir.path().join("draft"), "d\n").unwrap();

    let detail = read(&repo, &Selection::Wip).unwrap();

    assert_eq!(detail, Detail::Uncommitted(uncommitted(&repo).unwrap()));
}

#[test]
fn reading_a_commit_row_reads_that_commit() {
    let (_dir, repo) = fixture();
    let root = commit_files(&repo, &[("a", Some("1\n"))], "root");

    let detail = read(&repo, &Selection::Commit(root.into())).unwrap();

    let (commit, changes) = commit(&repo, root.into()).unwrap();
    assert_eq!(detail, Detail::of_commit(commit, changes));
}
