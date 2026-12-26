mod links;

use trunk_git::status::{Change, ChangedFile};
use trunk_git::test_repo::replace_with_a_link;

use crate::diff::fixtures::contents::content_id;
use crate::diff::fixtures::drawn::drawn_changes;
use links::{commit_as_a_link, one_file};

#[test]
fn a_commit_that_turned_a_file_into_a_link_lists_it_once() {
    let ctx = one_file();
    let commit = commit_as_a_link(&ctx);

    let files = ctx.list_commit_files(&commit).unwrap();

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
    let ctx = one_file();
    let commit = commit_as_a_link(&ctx);

    assert_eq!(ctx.commit_stat(&commit).unwrap().files_changed, 1);
}

#[test]
fn a_file_committed_as_a_link_shows_the_file_removed_then_the_link_added() {
    let ctx = one_file();
    let commit = commit_as_a_link(&ctx);

    let file = ctx.diff_commit_file(&commit, "a.txt").unwrap();

    assert_eq!(file.status, Some(Change::Typechange));
    assert_eq!(drawn_changes(&file), "-one\n+elsewhere");
}

#[test]
fn a_file_committed_as_a_link_names_the_content_of_both() {
    let ctx = one_file();
    let commit = commit_as_a_link(&ctx);

    let file = ctx.diff_commit_file(&commit, "a.txt").unwrap();

    assert_eq!((file.old_size, file.new_size), (Some(4), Some(9)));
    assert_eq!(
        (file.old_id, file.new_id),
        (Some(content_id(b"one\n")), Some(content_id(b"elsewhere")))
    );
}

#[test]
fn a_file_replaced_by_a_link_shows_both_among_the_unstaged_changes() {
    let ctx = one_file();
    replace_with_a_link(&ctx.repo(), "a.txt", "elsewhere");

    let file = ctx.diff_unstaged("a.txt").unwrap();

    assert_eq!(drawn_changes(&file), "-one\n+elsewhere");
}
