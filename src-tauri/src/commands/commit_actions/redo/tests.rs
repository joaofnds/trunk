use std::path::Path;

use git2::Repository;
use tempfile::TempDir;

use super::super::test_repo::{commit_file, make_repo, path_str, sig, state_map_for};
use super::*;

/// `base` with a child the soft reset an undo makes has just taken back.
fn undone_child_repo() -> (TempDir, Repository, git2::Oid, git2::Oid) {
    let (dir, repo) = make_repo();
    let base = commit_file(&repo, "base", &[], "f.txt", b"base\n");
    let undone = commit_file(&repo, "undone", &[base], "f.txt", b"undone\n");
    let base_commit = repo.find_object(base, None).unwrap();
    repo.reset(&base_commit, git2::ResetType::Soft, None)
        .unwrap();
    drop(base_commit);
    (dir, repo, base, undone)
}

/// Redo `undone` in `dir` as if the undo left HEAD at `expected_head`.
fn redo(
    dir: &TempDir,
    undone: &str,
    expected_head: &str,
    map: &OpenRepos,
) -> Result<(), TrunkError> {
    let path = path_str(dir);
    redo_commit_inner(
        &path,
        &RedoRequest {
            undone_oid: undone.parse()?,
            expected_head_oid: expected_head.parse()?,
            expected_path: &path,
        },
        map,
    )
}

/// A commit on `parents` that the branch never pointed at.
fn loose_commit(repo: &Repository, message: &str, parents: &[git2::Oid]) -> git2::Oid {
    let tree = repo.find_commit(parents[0]).unwrap().tree().unwrap();
    let parents: Vec<_> = parents
        .iter()
        .map(|oid| repo.find_commit(*oid).unwrap())
        .collect();
    let parents: Vec<_> = parents.iter().collect();
    let s = sig();
    repo.commit(None, &s, &s, message, &tree, &parents).unwrap()
}

#[test]
fn redo_restores_the_undone_commit_when_head_is_still_at_the_position_it_names() {
    let (dir, repo, base, undone) = undone_child_repo();
    let map = state_map_for(&dir);

    redo(&dir, &undone.to_string(), &base.to_string(), &map)
        .expect("HEAD is at `base`, so redo must succeed");

    assert_eq!(repo.head().unwrap().target(), Some(undone));
}

#[test]
fn redo_keeps_what_was_staged_and_written_since_the_undo() {
    let (dir, repo, base, undone) = undone_child_repo();
    std::fs::write(dir.path().join("later.txt"), b"staged\n").unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new("later.txt")).unwrap();
    index.write().unwrap();
    std::fs::write(dir.path().join("f.txt"), b"edited\n").unwrap();
    let map = state_map_for(&dir);

    redo(&dir, &undone.to_string(), &base.to_string(), &map).unwrap();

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
    let (dir, _repo, base, undone) = undone_child_repo();
    let map = state_map_for(&dir);

    redo(&dir, &undone.to_string(), &base.to_string(), &map).unwrap();

    let orig_head = std::fs::read_to_string(dir.path().join(".git/ORIG_HEAD")).unwrap();
    assert_eq!(orig_head.trim(), base.to_string());
}

#[test]
fn redo_refuses_when_head_has_moved_off_the_position_it_names() {
    let (dir, repo, base, undone) = undone_child_repo();
    let elsewhere = loose_commit(&repo, "elsewhere", &[base]);
    let map = state_map_for(&dir);

    let err = redo(&dir, &undone.to_string(), &elsewhere.to_string(), &map)
        .expect_err("HEAD is not where the undo left it");

    assert_eq!(err.code, Code::RedoStale);
    assert_eq!(repo.head().unwrap().target(), Some(base));
}

/// The backend cannot know what this app undid, but it can refuse to move the
/// branch anywhere an undo from here could not have come from.
#[test]
fn redo_refuses_a_commit_whose_parent_is_not_head() {
    let (dir, repo, base, undone) = undone_child_repo();
    let grandchild = loose_commit(&repo, "grandchild", &[undone]);
    let map = state_map_for(&dir);

    let err = redo(&dir, &grandchild.to_string(), &base.to_string(), &map)
        .expect_err("the grandchild's parent is not HEAD");

    assert_eq!(err.code, Code::RedoStale);
    assert_eq!(repo.head().unwrap().target(), Some(base));
}

#[test]
fn redo_refuses_a_merge_whose_first_parent_is_head() {
    let (dir, repo, base, undone) = undone_child_repo();
    let merge = loose_commit(&repo, "merge", &[base, undone]);
    let map = state_map_for(&dir);

    let err = redo(&dir, &merge.to_string(), &base.to_string(), &map)
        .expect_err("undo never takes back a merge");

    assert_eq!(err.code, Code::RedoStale);
    assert_eq!(repo.head().unwrap().target(), Some(base));
}

#[test]
fn redo_reports_a_commit_the_repository_no_longer_has() {
    let (dir, repo, base, _undone) = undone_child_repo();
    let map = state_map_for(&dir);

    let gone = "0123456789abcdef0123456789abcdef01234567";
    let err = redo(&dir, gone, &base.to_string(), &map).expect_err("no such commit");

    assert_eq!(err.code, Code::RedoMissing);
    assert_eq!(repo.head().unwrap().target(), Some(base));
}

#[test]
fn redo_reports_an_oid_that_names_no_commit() {
    let (dir, repo, base, _undone) = undone_child_repo();
    let blob = repo.blob(b"not a commit\n").unwrap();
    let map = state_map_for(&dir);

    let err =
        redo(&dir, &blob.to_string(), &base.to_string(), &map).expect_err("a blob is not a commit");

    assert_eq!(err.code, Code::RedoMissing);
    assert_eq!(repo.head().unwrap().target(), Some(base));
}

#[test]
fn redo_refuses_a_genuine_redo_in_a_different_repository() {
    // Two clones of the same history share every oid, so the undone commit is
    // a child of HEAD in both, and only the repository check tells them apart.
    let (dir_a, _repo_a, base_a, undone_a) = undone_child_repo();
    let (dir_b, repo_b, base_b, undone_b) = undone_child_repo();
    assert_eq!((base_a, undone_a), (base_b, undone_b));
    let mut map = state_map_for(&dir_a);
    map.register(
        path_str(&dir_b),
        crate::state::OpenRepo::new(dir_b.path().to_path_buf()),
    );

    let err = redo_commit_inner(
        &path_str(&dir_b),
        &RedoRequest {
            undone_oid: undone_a.into(),
            expected_head_oid: base_a.into(),
            expected_path: &path_str(&dir_a),
        },
        &map,
    )
    .expect_err("the redo belongs to dir_a, not dir_b");

    assert_eq!(err.code, Code::RedoStale);
    assert_eq!(repo_b.head().unwrap().target(), Some(base_b));
}
