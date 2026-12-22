use super::*;
use std::fs;
use tempfile::TempDir;

fn sig() -> git2::Signature<'static> {
    git2::Signature::new("Test", "test@example.com", &git2::Time::new(0, 0)).unwrap()
}

/// Init a repo and write one committed file on HEAD so the snapshot has a
/// real parent. Returns the `TempDir` (keep alive) and the open repo.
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
    tree.get_path(std::path::Path::new(path)).is_ok()
}

// Test A: an untracked-but-not-ignored workdir file IS present in the snapshot.
#[test]
fn untracked_file_is_included_in_snapshot() {
    let (dir, repo) = repo_with_initial_commit();
    fs::write(dir.path().join("new.txt"), b"uncommitted\n").unwrap();

    let oid = snapshot_working_tree(&repo).unwrap();

    assert!(
        tree_contains(&repo, oid, "new.txt"),
        "untracked-not-ignored file must appear in the snapshot tree"
    );
}

// C3: keep_snapshot_ref pins the snapshot under refs/trunk/review-snapshots/ so gc
// can't prune it; it is idempotent; prune_snapshot_ref removes one specific pin.
#[test]
fn keepalive_ref_pins_the_snapshot_commit() {
    let (dir, repo) = repo_with_initial_commit();
    fs::write(dir.path().join("new.txt"), b"uncommitted\n").unwrap();
    let oid = snapshot_working_tree(&repo).unwrap();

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
    let oid = snapshot_working_tree(&repo).unwrap();
    keep_snapshot_ref(&repo, oid).unwrap();

    keep_snapshot_ref(&repo, oid).unwrap();
}

#[test]
fn pruning_removes_the_keepalive_ref() {
    let (dir, repo) = repo_with_initial_commit();
    fs::write(dir.path().join("new.txt"), b"uncommitted\n").unwrap();
    let oid = snapshot_working_tree(&repo).unwrap();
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
    let oid = snapshot_working_tree(&repo).unwrap();

    prune_snapshot_ref(&repo, oid).unwrap();
}

// Test B: a file matching a .gitignore pattern is NOT present in the snapshot.
#[test]
fn ignored_file_is_excluded_from_snapshot() {
    let (dir, repo) = repo_with_initial_commit();
    fs::write(dir.path().join(".gitignore"), b"secret.txt\n").unwrap();
    fs::write(dir.path().join("secret.txt"), b"do not capture\n").unwrap();

    let oid = snapshot_working_tree(&repo).unwrap();

    assert!(
        !tree_contains(&repo, oid, "secret.txt"),
        "a .gitignore-matched file must NOT appear in the snapshot tree"
    );
    assert!(
        tree_contains(&repo, oid, ".gitignore"),
        "the .gitignore itself (not ignored) should still be captured"
    );
}

// Test C: the user's real .git/index is byte-for-byte unchanged by the call.
#[test]
fn real_index_is_untouched() {
    let (dir, repo) = repo_with_initial_commit();
    // The initial commit wrote a real .git/index. Capture its bytes.
    let index_path = dir.path().join(".git").join("index");
    let before = fs::read(&index_path).expect("repo with a commit has a .git/index");

    // Stage nothing extra; just snapshot a dirty workdir.
    fs::write(dir.path().join("new.txt"), b"uncommitted\n").unwrap();
    snapshot_working_tree(&repo).unwrap();

    let after = fs::read(&index_path).expect(".git/index must still exist");
    assert_eq!(
        before, after,
        "snapshot must NOT persist anything to the real .git/index"
    );
}

// workdir_tree_oid: two calls on an UNCHANGED workdir return the SAME oid,
// and it equals the tree of a snapshot_working_tree commit (deterministic).
#[test]
fn workdir_tree_oid_is_stable_and_matches_snapshot_tree() {
    let (dir, repo) = repo_with_initial_commit();
    fs::write(dir.path().join("new.txt"), b"uncommitted\n").unwrap();

    let first = workdir_tree_oid(&repo).unwrap();
    let second = workdir_tree_oid(&repo).unwrap();
    assert_eq!(
        first, second,
        "two calls on an unchanged workdir must return the same tree oid"
    );

    let snap = snapshot_working_tree(&repo).unwrap();
    let snap_tree = repo.find_commit(snap).unwrap().tree_id();
    assert_eq!(
        first, snap_tree,
        "workdir_tree_oid must equal the snapshot commit's tree id"
    );
}

// decide_snapshot REUSE: prior is the existing snapshot and the workdir is
// unchanged → returns (prior, false). Asserts BOTH the not-created flag and
// that the returned oid IS the prior commit oid (catches a tree-vs-commit mixup).
#[test]
fn decide_snapshot_reuses_unchanged_workdir() {
    let (dir, repo) = repo_with_initial_commit();
    fs::write(dir.path().join("new.txt"), b"uncommitted\n").unwrap();

    let prior = snapshot_working_tree(&repo).unwrap();
    let (oid, created) = decide_snapshot(&repo, SnapshotKind::Workdir, Some(prior)).unwrap();

    assert!(
        !created,
        "an unchanged workdir must NOT create a new snapshot"
    );
    assert_eq!(
        oid, prior,
        "reuse must return the prior commit oid unchanged"
    );
}

// decide_snapshot CREATE: the workdir changed after the prior snapshot →
// returns (new_oid, true) with new_oid != prior.
#[test]
fn decide_snapshot_creates_on_changed_workdir() {
    let (dir, repo) = repo_with_initial_commit();
    fs::write(dir.path().join("new.txt"), b"uncommitted\n").unwrap();
    let prior = snapshot_working_tree(&repo).unwrap();

    fs::write(dir.path().join("new.txt"), b"changed contents\n").unwrap();
    let (oid, created) = decide_snapshot(&repo, SnapshotKind::Workdir, Some(prior)).unwrap();

    assert!(created, "a changed workdir must create a new snapshot");
    assert_ne!(
        oid, prior,
        "the new snapshot oid must differ from the prior"
    );
}

// decide_snapshot FIRST snapshot: prior is None → always creates.
#[test]
fn decide_snapshot_creates_first_snapshot() {
    let (dir, repo) = repo_with_initial_commit();
    fs::write(dir.path().join("new.txt"), b"uncommitted\n").unwrap();

    let (oid, created) = decide_snapshot(&repo, SnapshotKind::Workdir, None).unwrap();

    assert!(created, "first snapshot (prior=None) must create");
    assert!(
        tree_contains(&repo, oid, "new.txt"),
        "the first snapshot must reflect the workdir"
    );
}

// Test D: a freshly init'd repo with zero commits (unborn HEAD) snapshots
// without error and yields a parent-less commit reflecting the workdir.
#[test]
fn unborn_head_snapshots_without_parent() {
    let dir = TempDir::new().unwrap();
    let repo = git2::Repository::init(dir.path()).unwrap();
    fs::write(dir.path().join("first.txt"), b"hello\n").unwrap();

    let oid = snapshot_working_tree(&repo).unwrap();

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

// Read a file's blob bytes out of a snapshot commit's tree.
fn blob_at(repo: &git2::Repository, commit_oid: git2::Oid, path: &str) -> Vec<u8> {
    let tree = repo.find_commit(commit_oid).unwrap().tree().unwrap();
    let entry = tree.get_path(std::path::Path::new(path)).unwrap();
    repo.find_blob(entry.id()).unwrap().content().to_vec()
}

// The INDEX snapshot captures staged content, NOT the working tree.
// For a partially-staged file the two diverge — this is exactly why staged comments
// anchor to the index snapshot, not the workdir one. Capture the index snapshot
// FIRST: workdir_tree_oid swaps a throwaway index into the repo handle, after which
// repo.index() would no longer reflect the on-disk staged index.
#[test]
fn index_snapshot_captures_staged_not_workdir() {
    let (dir, repo) = repo_with_initial_commit(); // committed.txt = "original\n"
    fs::write(dir.path().join("committed.txt"), b"staged\n").unwrap();
    {
        let mut idx = repo.index().unwrap();
        idx.add_path(std::path::Path::new("committed.txt")).unwrap();
        idx.write().unwrap();
    }
    // A further, UNSTAGED edit on top — so index ("staged") ≠ workdir ("workdir").
    fs::write(dir.path().join("committed.txt"), b"workdir\n").unwrap();

    let index_snap = snapshot(&repo, SnapshotKind::Index).unwrap();
    assert_eq!(
        blob_at(&repo, index_snap, "committed.txt"),
        b"staged\n",
        "index snapshot must capture the STAGED content"
    );

    let workdir_snap = snapshot(&repo, SnapshotKind::Workdir).unwrap();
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

// decide_snapshot(Index) reuses when the index is unchanged.
#[test]
fn decide_snapshot_index_reuses_when_index_unchanged() {
    let (dir, repo) = repo_with_initial_commit();
    fs::write(dir.path().join("committed.txt"), b"staged\n").unwrap();
    {
        let mut idx = repo.index().unwrap();
        idx.add_path(std::path::Path::new("committed.txt")).unwrap();
        idx.write().unwrap();
    }
    let prior = snapshot(&repo, SnapshotKind::Index).unwrap();

    let (oid, created) = decide_snapshot(&repo, SnapshotKind::Index, Some(prior)).unwrap();
    assert_eq!(oid, prior, "unchanged index must reuse the prior snapshot");
    assert!(!created, "reuse must not create a new commit");
}

#[test]
fn a_snapshot_commit_carries_the_snapshot_author() {
    let (_dir, repo) = repo_with_initial_commit();
    let oid = snapshot_working_tree(&repo).unwrap();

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
