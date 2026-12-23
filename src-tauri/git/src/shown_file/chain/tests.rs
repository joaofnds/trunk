mod merges;
mod special_modes;

use crate::line_origin::{LineOrigin, Refusal, UncommittedChange};
use crate::shown_file::ShownFile;
use crate::shown_file::test_sides::{
    STAGED, UNSTAGED, UNTRACKED, commit_beside_head, held, origins, refusal, signature,
    staged_rename_from_latin1, write,
};
use crate::test_repo::{commit_files, fixture, head_commit, skip_worktree, stage, stage_move};
use std::path::Path;

#[test]
fn holds_every_line_of_a_commit_on_that_commit() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("a\nb\n"))]);
    let head = head_commit(&repo);

    assert_eq!(
        origins(&repo, ShownFile::Commit(head), "f"),
        vec![held(head, "f", 1), held(head, "f", 2)]
    );
}

#[test]
fn holds_every_line_of_head_on_heads_commit() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("a\nb\n"))]);
    let head = head_commit(&repo);

    assert_eq!(
        origins(&repo, ShownFile::Head, "f"),
        vec![held(head, "f", 1), held(head, "f", 2)]
    );
}

#[test]
fn walks_the_working_tree_through_the_index_to_head() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("a\nb\n"))]);
    let head = head_commit(&repo);
    stage(&repo, &[("f", "a\nstaged\nb\n")]);
    write(&repo, "f", b"a\nstaged\nb\nunstaged\n");

    let found = origins(&repo, ShownFile::WorkingTree, "f");

    assert_eq!(
        found,
        vec![held(head, "f", 1), STAGED, held(head, "f", 2), UNSTAGED]
    );
}

#[test]
fn writes_every_line_of_an_untracked_file_by_untracked() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("other", Some("x\n"))]);
    write(&repo, "f", b"a\nb\n");

    assert_eq!(
        origins(&repo, ShownFile::WorkingTree, "f"),
        vec![UNTRACKED, UNTRACKED]
    );
}

#[test]
fn writes_every_line_of_a_file_removed_from_the_index_by_untracked() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("a\n"))]);
    let mut index = repo.index().unwrap();
    index.remove_path(Path::new("f")).unwrap();
    index.write().unwrap();

    assert_eq!(origins(&repo, ShownFile::WorkingTree, "f"), vec![UNTRACKED]);
}

#[test]
fn writes_the_index_on_an_unborn_branch_by_staged() {
    let (_dir, repo) = fixture();
    stage(&repo, &[("f", "a\n")]);

    assert_eq!(origins(&repo, ShownFile::Index, "f"), vec![STAGED]);
}

#[test]
fn holds_a_staged_move_on_heads_old_path() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("old.txt", Some("one\ntwo\nthree\nfour\n"))]);
    let head = head_commit(&repo);
    stage_move(&repo, "old.txt", "new.txt");

    let found = origins(&repo, ShownFile::Index, "new.txt");

    assert_eq!(
        found,
        (1..=4)
            .map(|line| held(head, "old.txt", line))
            .collect::<Vec<_>>()
    );
}

#[test]
fn reads_working_tree_line_endings_as_git_stores_them() {
    let (_dir, repo) = fixture();
    commit_files(
        &repo,
        &[(".gitattributes", Some("f text\n")), ("f", Some("a\nb\n"))],
    );
    let head = head_commit(&repo);
    write(&repo, "f", b"a\r\nb\r\n");

    assert_eq!(
        origins(&repo, ShownFile::WorkingTree, "f"),
        vec![held(head, "f", 1), held(head, "f", 2)]
    );
}

#[test]
fn walks_a_stash_over_its_base_as_one_change() {
    let (_dir, mut repo) = fixture();
    commit_files(&repo, &[("f", Some("a\nb\n"))]);
    let base = head_commit(&repo);
    stage(&repo, &[("f", "a\nstaged\nb\n")]);
    write(&repo, "f", b"a\nstaged\nb\nunstaged\n");
    let stash = repo.stash_save(&signature(), "wip", None).unwrap();

    let found = origins(&repo, ShownFile::Stash(stash), "f");

    let stashed = LineOrigin::Written(UncommittedChange::Stashed);
    assert_eq!(
        found,
        vec![
            held(base, "f", 1),
            stashed.clone(),
            held(base, "f", 2),
            stashed
        ]
    );
}

#[test]
fn walks_a_review_snapshot_over_its_parent() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("a\n"))]);
    let parent = head_commit(&repo);
    let snapshot = commit_beside_head(&repo, &[("f", "a\nkept\n")]);

    let found = origins(&repo, ShownFile::Snapshot(snapshot), "f");

    assert_eq!(
        found,
        vec![
            held(parent, "f", 1),
            LineOrigin::Written(UncommittedChange::KeptByReview)
        ]
    );
}

#[test]
#[cfg(unix)]
fn refuses_a_staged_rename_from_a_path_that_is_not_utf8() {
    let (_dir, repo) = fixture();
    staged_rename_from_latin1(&repo);

    assert_eq!(
        refusal(&repo, ShownFile::Index, "cafe.txt"),
        Refusal::PathNotUtf8
    );
}

#[test]
fn holds_a_stashed_file_on_the_path_its_staged_rename_left() {
    let (_dir, mut repo) = fixture();
    commit_files(&repo, &[("old.txt", Some("1\n2\n3\n4\n5\n"))]);
    let base = head_commit(&repo);
    stage_move(&repo, "old.txt", "new.txt");
    write(&repo, "new.txt", b"1\n2\n3\n4\n5\n6\n");
    let stash = repo.stash_save(&signature(), "wip", None).unwrap();

    let found = origins(&repo, ShownFile::Stash(stash), "new.txt");

    let mut expected: Vec<LineOrigin> = (1..=5).map(|line| held(base, "old.txt", line)).collect();
    expected.push(LineOrigin::Written(UncommittedChange::Stashed));
    assert_eq!(found, expected);
}

#[test]
fn writes_an_edit_to_a_skip_worktree_file_by_unstaged() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("a\nb\n"))]);
    let head = head_commit(&repo);
    skip_worktree(&repo, "f");
    write(&repo, "f", b"a\nb\nc\n");

    assert_eq!(
        origins(&repo, ShownFile::WorkingTree, "f"),
        vec![held(head, "f", 1), held(head, "f", 2), UNSTAGED]
    );
}

#[test]
fn writes_a_stat_clean_file_a_text_attribute_renormalizes_by_unstaged() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("a\r\nb\r\n"))]);
    write(&repo, ".gitattributes", b"f text\n");

    assert_eq!(
        origins(&repo, ShownFile::WorkingTree, "f"),
        vec![UNSTAGED, UNSTAGED]
    );
}

#[test]
fn writes_every_line_of_a_snapshot_with_no_parent_by_the_review() {
    let (_dir, repo) = fixture();
    let tree = {
        let mut builder = repo.treebuilder(None).unwrap();
        builder
            .insert("f", repo.blob(b"a\nb\n").unwrap(), 0o100_644)
            .unwrap();
        repo.find_tree(builder.write().unwrap()).unwrap()
    };
    let snapshot = repo
        .commit(None, &signature(), &signature(), "root", &tree, &[])
        .unwrap();

    let kept = LineOrigin::Written(UncommittedChange::KeptByReview);
    assert_eq!(
        origins(&repo, ShownFile::Snapshot(snapshot), "f"),
        vec![kept.clone(), kept]
    );
}
