mod links;

use trunk_git::diff_stat::DiffStat;
use trunk_git::file_stat::FileStat;
use trunk_git::status::{Change, ChangedFile};
use trunk_git::test_repo::replace_with_a_link;

use crate::diff::fixtures::contents::content_id;
use crate::diff::fixtures::drawn::drawn_changes;
use links::{commit_as_a_link, one_file};

#[test]
fn a_commit_that_turned_a_file_into_a_link_lists_it_once() {
    let context = one_file();
    let commit = commit_as_a_link(&context);

    let files = context.list_commit_files(&commit).unwrap();

    assert_eq!(
        files,
        [ChangedFile {
            path: "a.txt".into(),
            old_path: None,
            change: Change::Typechange
        }]
    );
}

#[test]
fn a_commit_that_turned_a_file_into_a_link_counts_one_file() {
    let context = one_file();
    let commit = commit_as_a_link(&context).parse().unwrap();

    let stats = context.commit_stats_batch(&[commit]).unwrap();

    assert_eq!(
        stats[&commit],
        DiffStat {
            insertions: 1,
            deletions: 1,
            files_changed: 1,
        }
    );
}

#[test]
fn a_file_committed_as_a_link_counts_the_lines_of_both_together() {
    let context = one_file();
    let commit = commit_as_a_link(&context);

    assert_eq!(
        context.commit_stat(&commit).unwrap(),
        [FileStat {
            path: "a.txt".into(),
            insertions: 1,
            deletions: 1,
        }]
    );
}

#[test]
fn a_file_committed_as_a_link_shows_the_file_removed_then_the_link_added() {
    let context = one_file();
    let commit = commit_as_a_link(&context);

    let file = context.diff_commit_file(&commit, "a.txt").unwrap();

    assert_eq!(file.status, Some(Change::Typechange));
    assert_eq!(drawn_changes(&file), "-one\n+elsewhere");
}

#[test]
fn a_file_committed_as_a_link_names_the_content_of_both() {
    let context = one_file();
    let commit = commit_as_a_link(&context);

    let file = context.diff_commit_file(&commit, "a.txt").unwrap();

    assert_eq!((file.old_size, file.new_size), (Some(4), Some(9)));
    assert_eq!(
        (file.old_id, file.new_id),
        (Some(content_id(b"one\n")), Some(content_id(b"elsewhere")))
    );
}

#[test]
fn a_file_replaced_by_a_link_shows_both_among_the_unstaged_changes() {
    let context = one_file();
    replace_with_a_link(&context.repo(), "a.txt", "elsewhere");

    let file = context.diff_unstaged("a.txt").unwrap();

    assert_eq!(drawn_changes(&file), "-one\n+elsewhere");
}
