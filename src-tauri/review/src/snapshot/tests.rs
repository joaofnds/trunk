use super::*;
use std::fs;
use tempfile::TempDir;
use trunk_git::tree_entry;

fn sig() -> git2::Signature<'static> {
    git2::Signature::new("Test", "test@example.com", &git2::Time::new(0, 0)).unwrap()
}

fn repo_with_initial_commit() -> (TempDir, git2::Repository) {
    let dir = TempDir::new().unwrap();
    let repo = git2::Repository::init(dir.path()).unwrap();
    fs::write(dir.path().join("committed.txt"), b"original\n").unwrap();
    {
        let mut index = repo.index().unwrap();
        index
            .add_path(std::path::Path::new("committed.txt"))
            .unwrap();
        index.write().unwrap();
        let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
        let s = sig();
        repo.commit(Some("HEAD"), &s, &s, "initial", &tree, &[])
            .unwrap();
    }
    (dir, repo)
}

fn tree_contains(repo: &git2::Repository, oid: git2::Oid, path: &str) -> bool {
    let commit = repo.find_commit(oid).unwrap();
    let tree = commit.tree().unwrap();
    tree_entry::at(&tree, std::path::Path::new(path))
        .unwrap()
        .is_some()
}

#[test]
fn untracked_file_is_included_in_snapshot() {
    let (dir, repo) = repo_with_initial_commit();
    fs::write(dir.path().join("new.txt"), b"uncommitted\n").unwrap();

    let oid = current(&repo, SnapshotKind::Workdir, None).unwrap();

    assert!(
        tree_contains(&repo, oid, "new.txt"),
        "untracked-not-ignored file must appear in the snapshot tree"
    );
}

#[test]
fn keepalive_ref_pins_the_snapshot_commit() {
    let (dir, repo) = repo_with_initial_commit();
    fs::write(dir.path().join("new.txt"), b"uncommitted\n").unwrap();
    let oid = current(&repo, SnapshotKind::Workdir, None).unwrap();

    keep_snapshot_ref(&repo, oid).unwrap();

    let name = format!("{SNAPSHOT_REF_PREFIX}{oid}");
    assert_eq!(
        repo.find_reference(&name).unwrap().target().unwrap(),
        oid,
        "keepalive ref must point at the snapshot commit"
    );
}

#[test]
fn re_pinning_a_reused_snapshot_is_idempotent() {
    let (dir, repo) = repo_with_initial_commit();
    fs::write(dir.path().join("new.txt"), b"uncommitted\n").unwrap();
    let oid = current(&repo, SnapshotKind::Workdir, None).unwrap();
    keep_snapshot_ref(&repo, oid).unwrap();

    keep_snapshot_ref(&repo, oid).unwrap();
}

#[test]
fn pruning_removes_the_keepalive_ref() {
    let (dir, repo) = repo_with_initial_commit();
    fs::write(dir.path().join("new.txt"), b"uncommitted\n").unwrap();
    let oid = current(&repo, SnapshotKind::Workdir, None).unwrap();
    keep_snapshot_ref(&repo, oid).unwrap();
    let name = format!("{SNAPSHOT_REF_PREFIX}{oid}");

    prune_snapshot_ref(&repo, oid).unwrap();

    assert!(
        repo.find_reference(&name).is_err(),
        "prune_snapshot_ref must remove the keepalive ref"
    );
}

#[test]
fn pruning_an_unpinned_oid_is_idempotent() {
    let (dir, repo) = repo_with_initial_commit();
    fs::write(dir.path().join("new.txt"), b"uncommitted\n").unwrap();
    let oid = current(&repo, SnapshotKind::Workdir, None).unwrap();

    prune_snapshot_ref(&repo, oid).unwrap();
}

#[test]
fn ignored_file_is_excluded_from_snapshot() {
    let (dir, repo) = repo_with_initial_commit();
    fs::write(dir.path().join(".gitignore"), b"secret.txt\n").unwrap();
    fs::write(dir.path().join("secret.txt"), b"do not capture\n").unwrap();

    let oid = current(&repo, SnapshotKind::Workdir, None).unwrap();

    assert!(
        !tree_contains(&repo, oid, "secret.txt"),
        "a .gitignore-matched file must NOT appear in the snapshot tree"
    );
    assert!(
        tree_contains(&repo, oid, ".gitignore"),
        "the .gitignore itself (not ignored) should still be captured"
    );
}

#[test]
fn a_tracked_file_that_matches_an_ignore_rule_is_captured() {
    let (dir, repo) = repo_with_initial_commit();
    fs::write(dir.path().join(".gitignore"), b"committed.txt\n").unwrap();
    fs::write(dir.path().join("committed.txt"), b"changed\n").unwrap();

    let oid = current(&repo, SnapshotKind::Workdir, None).unwrap();

    assert_eq!(blob_at(&repo, oid, "committed.txt"), b"changed\n");
}

#[test]
fn a_capture_leaves_the_callers_index_as_it_was() {
    let (dir, repo) = repo_with_initial_commit();
    fs::write(dir.path().join("committed.txt"), b"workdir\n").unwrap();
    current(&repo, SnapshotKind::Workdir, None).unwrap();

    let staged = current(&repo, SnapshotKind::Index, None).unwrap();

    assert_eq!(blob_at(&repo, staged, "committed.txt"), b"original\n");
}

#[test]
fn a_linked_worktree_captures_its_own_files() {
    let (dir, repo) = repo_with_initial_commit();
    let linked_path = dir.path().join("linked");
    let linked = repo.worktree("linked", &linked_path, None).unwrap();
    fs::write(linked_path.join("committed.txt"), b"in the worktree\n").unwrap();
    let linked = git2::Repository::open_from_worktree(&linked).unwrap();

    let oid = current(&linked, SnapshotKind::Workdir, None).unwrap();

    assert_eq!(blob_at(&linked, oid, "committed.txt"), b"in the worktree\n");
}

#[test]
fn real_index_is_untouched() {
    let (dir, repo) = repo_with_initial_commit();
    let index_path = dir.path().join(".git").join("index");
    let before = fs::read(&index_path).expect("repo with a commit has a .git/index");

    fs::write(dir.path().join("new.txt"), b"uncommitted\n").unwrap();
    current(&repo, SnapshotKind::Workdir, None).unwrap();

    let after = fs::read(&index_path).expect(".git/index must still exist");
    assert_eq!(
        before, after,
        "snapshot must NOT persist anything to the real .git/index"
    );
}

#[test]
fn the_working_files_tree_is_stable_and_matches_snapshot_tree() {
    let (dir, repo) = repo_with_initial_commit();
    fs::write(dir.path().join("new.txt"), b"uncommitted\n").unwrap();

    let first = working_files::write_tree(&repo).unwrap();
    let second = working_files::write_tree(&repo).unwrap();
    assert_eq!(
        first, second,
        "two calls on an unchanged workdir must return the same tree oid"
    );

    let snap = current(&repo, SnapshotKind::Workdir, None).unwrap();
    let snap_tree = repo.find_commit(snap).unwrap().tree_id();
    assert_eq!(
        first, snap_tree,
        "the working files' tree must equal the snapshot commit's tree id"
    );
}

#[test]
fn an_unchanged_workdir_keeps_its_snapshot() {
    let (dir, repo) = repo_with_initial_commit();
    fs::write(dir.path().join("new.txt"), b"uncommitted\n").unwrap();
    let prior = current(&repo, SnapshotKind::Workdir, None).unwrap();

    let now = current(&repo, SnapshotKind::Workdir, Some(prior)).unwrap();

    assert_eq!(now, prior);
}

#[test]
fn a_changed_workdir_gets_a_new_snapshot() {
    let (dir, repo) = repo_with_initial_commit();
    fs::write(dir.path().join("new.txt"), b"uncommitted\n").unwrap();
    let prior = current(&repo, SnapshotKind::Workdir, None).unwrap();
    fs::write(dir.path().join("new.txt"), b"changed contents\n").unwrap();

    let now = current(&repo, SnapshotKind::Workdir, Some(prior)).unwrap();

    assert_eq!(blob_at(&repo, now, "new.txt"), b"changed contents\n");
}

#[test]
fn a_repository_with_no_snapshot_yet_gets_one() {
    let (dir, repo) = repo_with_initial_commit();
    fs::write(dir.path().join("new.txt"), b"uncommitted\n").unwrap();

    let first = current(&repo, SnapshotKind::Workdir, None).unwrap();

    assert!(tree_contains(&repo, first, "new.txt"));
}

#[test]
fn unborn_head_snapshots_without_parent() {
    let dir = TempDir::new().unwrap();
    let repo = git2::Repository::init(dir.path()).unwrap();
    fs::write(dir.path().join("first.txt"), b"hello\n").unwrap();

    let oid = current(&repo, SnapshotKind::Workdir, None).unwrap();

    let commit = repo.find_commit(oid).unwrap();
    assert_eq!(
        commit.parent_count(),
        0,
        "unborn-HEAD snapshot must have no parent"
    );
    assert!(
        tree_contains(&repo, oid, "first.txt"),
        "the snapshot tree must reflect the workdir even with no commits yet"
    );
}

fn blob_at(repo: &git2::Repository, commit_oid: git2::Oid, path: &str) -> Vec<u8> {
    let tree = repo.find_commit(commit_oid).unwrap().tree().unwrap();
    let entry = tree_entry::at(&tree, std::path::Path::new(path))
        .unwrap()
        .unwrap();
    repo.find_blob(entry.id()).unwrap().content().to_vec()
}

#[test]
fn index_snapshot_captures_staged_not_workdir() {
    let (dir, repo) = repo_with_initial_commit();
    fs::write(dir.path().join("committed.txt"), b"staged\n").unwrap();
    {
        let mut idx = repo.index().unwrap();
        idx.add_path(std::path::Path::new("committed.txt")).unwrap();
        idx.write().unwrap();
    }
    // A further, unstaged edit on top, so the index and the working tree differ.
    fs::write(dir.path().join("committed.txt"), b"workdir\n").unwrap();

    let index_snap = current(&repo, SnapshotKind::Index, None).unwrap();
    assert_eq!(
        blob_at(&repo, index_snap, "committed.txt"),
        b"staged\n",
        "index snapshot must capture the STAGED content"
    );

    let workdir_snap = current(&repo, SnapshotKind::Workdir, None).unwrap();
    assert_eq!(
        blob_at(&repo, workdir_snap, "committed.txt"),
        b"workdir\n",
        "workdir snapshot must capture the WORKING-TREE content"
    );

    assert_ne!(
        repo.find_commit(index_snap).unwrap().tree_id(),
        repo.find_commit(workdir_snap).unwrap().tree_id(),
        "index and workdir snapshots must be distinct trees when partially staged"
    );
}

#[test]
fn an_unchanged_index_keeps_its_snapshot() {
    let (dir, repo) = repo_with_initial_commit();
    fs::write(dir.path().join("committed.txt"), b"staged\n").unwrap();
    {
        let mut idx = repo.index().unwrap();
        idx.add_path(std::path::Path::new("committed.txt")).unwrap();
        idx.write().unwrap();
    }
    let prior = current(&repo, SnapshotKind::Index, None).unwrap();

    let now = current(&repo, SnapshotKind::Index, Some(prior)).unwrap();

    assert_eq!(now, prior);
}

#[test]
fn a_snapshot_commit_carries_the_snapshot_author() {
    let (_dir, repo) = repo_with_initial_commit();
    let oid = current(&repo, SnapshotKind::Workdir, None).unwrap();

    assert!(carries_snapshot_author(&repo.find_commit(oid).unwrap()));
}

#[test]
fn a_users_own_commit_does_not_carry_the_snapshot_author() {
    let (_dir, repo) = repo_with_initial_commit();
    let head = repo.head().unwrap().peel_to_commit().unwrap();

    assert!(
        !carries_snapshot_author(&head),
        "a legacy thread on a real commit must never be read as one on a snapshot, \
             or it would go stale the moment the working tree moved",
    );
}

mod when_an_untracked_repository_is_nested_in_the_working_tree {
    use super::*;
    use std::path::Path;
    use trunk_git::test_repo::{commit_files, head_commit};

    #[test]
    fn holds_the_commit_it_is_at() {
        let (dir, repo) = repo_with_initial_commit();
        let nested = git2::Repository::init(dir.path().join("nested")).unwrap();
        commit_files(&nested, &[("inside.txt", Some("1\n"))]);

        let oid = current(&repo, SnapshotKind::Workdir, None).unwrap();

        let tree = repo.find_commit(oid).unwrap().tree().unwrap();
        let held = tree_entry::at(&tree, Path::new("nested")).unwrap();
        assert_eq!(held.unwrap().id(), head_commit(&nested));
    }

    #[test]
    fn is_the_working_files_until_one_changes() {
        let (dir, repo) = repo_with_initial_commit();
        let nested = git2::Repository::init(dir.path().join("nested")).unwrap();
        commit_files(&nested, &[("inside.txt", Some("1\n"))]);
        let oid = current(&repo, SnapshotKind::Workdir, None).unwrap();

        let files = working_files::in_memory(dir.path()).unwrap();

        let tree = repo.find_commit(oid).unwrap().tree().unwrap();
        assert!(index_holds(&repo, &files, &tree).unwrap());
    }

    #[test]
    fn leaves_it_out_until_it_has_a_commit() {
        let (dir, repo) = repo_with_initial_commit();
        git2::Repository::init(dir.path().join("nested")).unwrap();
        fs::write(dir.path().join("nested/inside.txt"), "1\n").unwrap();
        fs::write(dir.path().join("new.txt"), "1\n").unwrap();

        let oid = current(&repo, SnapshotKind::Workdir, None).unwrap();

        assert!(tree_contains(&repo, oid, "new.txt"));
        assert!(!tree_contains(&repo, oid, "nested"));
    }
}
