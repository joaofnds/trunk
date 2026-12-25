use git2::ObjectType;
use trunk_git::object_id::ObjectId;
use trunk_git::status::{Change, ChangedFile};
use trunk_git::test_repo::{commit_files, head_commit, replace_with_a_link, stage_link};
use trunk_lib::file_diff::{DiffOrigin, FileDiff};

use crate::common::context::TestContext;

fn one_file() -> TestContext {
    TestContext::builder()
        .with_file("a.txt", "one\n")
        .with_commit("first")
        .build()
}

/// The commit that turned `a.txt` into a link to `elsewhere`.
fn commit_as_a_link(ctx: &TestContext) -> String {
    let repo = ctx.repo();
    stage_link(&repo, "a.txt", "elsewhere");
    commit_files(&repo, &[]);

    head_commit(&repo).to_string()
}

fn changed_lines(file: &FileDiff) -> Vec<(DiffOrigin, &str)> {
    file.hunks
        .iter()
        .flat_map(|hunk| &hunk.lines)
        .filter(|line| line.origin != DiffOrigin::NoNewline)
        .map(|line| (line.origin, line.content.trim_end()))
        .collect()
}

#[test]
fn a_commit_that_turned_a_file_into_a_link_lists_it_once() {
    let ctx = one_file();
    let commit = commit_as_a_link(&ctx);

    let files = ctx.list_commit_files(&commit).unwrap();

    assert_eq!(
        files,
        [ChangedFile {
            path: b"a.txt".to_vec(),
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
    assert_eq!(
        changed_lines(&file),
        [(DiffOrigin::Delete, "one"), (DiffOrigin::Add, "elsewhere")]
    );
}

#[test]
fn a_file_committed_as_a_link_names_the_content_of_both() {
    let ctx = one_file();
    let commit = commit_as_a_link(&ctx);

    let file = ctx.diff_commit_file(&commit, "a.txt").unwrap();

    let id = |content: &[u8]| -> ObjectId {
        git2::Oid::hash_object(ObjectType::Blob, content)
            .unwrap()
            .into()
    };
    assert_eq!((file.old_size, file.new_size), (Some(4), Some(9)));
    assert_eq!(
        (file.old_id, file.new_id),
        (Some(id(b"one\n")), Some(id(b"elsewhere")))
    );
}

#[test]
fn a_file_replaced_by_a_link_shows_both_among_the_unstaged_changes() {
    let ctx = one_file();
    replace_with_a_link(&ctx.repo(), "a.txt", "elsewhere");

    let file = ctx.diff_unstaged("a.txt").unwrap();

    assert_eq!(
        changed_lines(&file),
        [(DiffOrigin::Delete, "one"), (DiffOrigin::Add, "elsewhere")]
    );
}
