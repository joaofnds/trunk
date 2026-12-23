use std::path::Path;

use git2::Repository;
use tempfile::TempDir;

use super::super::test_repo::{commit_file, make_repo};
use super::*;

/// A repository whose tip the soft reset an undo makes has just taken back.
fn undone_child_repo() -> (TempDir, Repository, Undo) {
    let (dir, repo) = make_repo();
    let base = commit_file(&repo, "base", &[], "f.txt", b"base\n");
    let undone = commit_file(&repo, "undone", &[base], "f.txt", b"undone\n");
    let base_commit = repo.find_object(base, None).unwrap();
    repo.reset(&base_commit, git2::ResetType::Soft, None)
        .unwrap();
    drop(base_commit);
    let undo = Undo {
        undone: undone.into(),
        lands_on: base.into(),
    };

    (dir, repo, undo)
}

#[test]
fn redo_restores_the_undone_commit_when_head_is_still_at_the_position_it_names() {
    let (_dir, repo, undo) = undone_child_repo();

    redo(&repo, undo).expect("HEAD is at `base`, so redo must succeed");

    assert_eq!(repo.head().unwrap().target(), Some(undo.undone.oid()));
}

#[test]
fn redo_keeps_what_was_staged_and_written_since_the_undo() {
    let (dir, repo, undo) = undone_child_repo();
    std::fs::write(dir.path().join("later.txt"), b"staged\n").unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new("later.txt")).unwrap();
    index.write().unwrap();
    std::fs::write(dir.path().join("f.txt"), b"edited\n").unwrap();

    redo(&repo, undo).unwrap();

    let index = repo.index().unwrap();
    assert!(index.get_path(Path::new("later.txt"), 0).is_some());
    assert_eq!(
        std::fs::read(dir.path().join("f.txt")).unwrap(),
        b"edited\n"
    );
}

/// The git binary does the reset so the user's own git finds what a reset of
/// theirs would leave: `ORIG_HEAD` naming where the branch was.
#[test]
fn redo_leaves_orig_head_where_the_branch_was() {
    let (dir, repo, undo) = undone_child_repo();

    redo(&repo, undo).unwrap();

    let orig_head = std::fs::read_to_string(dir.path().join(".git/ORIG_HEAD")).unwrap();
    assert_eq!(orig_head.trim(), undo.lands_on.to_string());
}
