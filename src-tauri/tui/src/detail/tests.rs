use std::fs;

use trunk_git::status::{Change, ChangedFile, working_tree};
use trunk_git::test_repo::{fixture, stage_link};

use super::{Changes, Detail, Selection, commit, read};
use crate::fixture::commit_files;

fn file(path: &str, change: Change) -> ChangedFile {
    ChangedFile {
        path: path.into(),
        old_path: None,
        change,
    }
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
fn reading_the_wip_row_reads_the_uncommitted_changes() {
    let (dir, repo) = fixture();
    fs::write(dir.path().join("draft"), "d\n").unwrap();

    let detail = read(&repo, &Selection::Wip).unwrap();

    assert_eq!(detail, Detail::Uncommitted(working_tree(&repo).unwrap()));
}

#[test]
fn reading_a_commit_row_reads_that_commit() {
    let (_dir, repo) = fixture();
    let root = commit_files(&repo, &[("a", Some("1\n"))], "root");

    let detail = read(&repo, &Selection::Commit(root.into())).unwrap();

    let (commit, changes) = commit(&repo, root.into()).unwrap();
    assert_eq!(detail, Detail::of_commit(commit, changes));
}
