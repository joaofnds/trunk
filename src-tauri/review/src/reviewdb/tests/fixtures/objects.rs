use std::path::PathBuf;

use trunk_git::commit_id::CommitId;
use trunk_git::test_repo::{by, commit_beside, git, head_commit};

use crate::test_context::TestContext;

/// An outside actor's `git gc`: drop any keepalive ref Trunk holds the commit
/// with, then prune, and assert the object really is unreachable, since a gc
/// that kept it would make the caller's test vacuous.
///
/// git2 0.21 exposes no gc or prune API, so this shells out, as the other gc
/// tests in this suite do.
pub(crate) fn collect_the_object(context: &TestContext, oid: CommitId) {
    let repo = context.repo();
    crate::snapshot::prune_snapshot_ref(&repo, oid.oid()).unwrap();

    git(context.repo_path(), &["gc", "--prune=now"]);

    let fresh = context.repo();
    assert!(
        fresh.find_commit(oid.oid()).is_err(),
        "the test needs the object gone, and gc kept {oid}",
    );
}

/// A commit off HEAD that claims the author every review snapshot carries,
/// `Trunk <review@trunk.local>` at epoch 0, as a fetched commit can. Trunk never
/// minted it. Its `a.txt` matches neither the index nor the worktree, the way a
/// commit fetched from elsewhere would, so a reader that took it for a snapshot
/// would find it superseded.
pub(crate) fn a_commit_impersonating_a_snapshot(context: &TestContext) -> CommitId {
    let impostor =
        git2::Signature::new("Trunk", "review@trunk.local", &git2::Time::new(0, 0)).unwrap();
    let repo = context.repo();
    let files = [("a.txt", Some("what the fetched commit says\n"))];

    let head = head_commit(&repo);
    let commit = commit_beside(&repo, &[head], &files, &impostor, "fetched from elsewhere");
    repo.reference("refs/remotes/origin/impostor", commit, false, "fetch")
        .unwrap();

    commit.into()
}

pub(crate) fn a_commit_off_every_branch(context: &TestContext) -> CommitId {
    let repo = context.repo();
    let files = [("a.txt", Some("what the rebase dropped\n"))];

    let head = head_commit(&repo);

    commit_beside(&repo, &[head], &files, &by("Ada", 1), "rebased away").into()
}

pub(crate) fn loose_object(context: &TestContext, oid: CommitId) -> PathBuf {
    let written = oid.to_string();

    context
        .repo_path()
        .join(".git/objects")
        .join(&written[..2])
        .join(&written[2..])
}

pub(crate) fn make_the_object_unreadable(context: &TestContext, oid: CommitId) {
    let loose = loose_object(context, oid);
    std::fs::remove_file(&loose).unwrap();
    std::fs::write(&loose, b"not a git object").unwrap();

    let fresh = context.repo();
    let error = fresh
        .find_commit(oid.oid())
        .expect_err("the test needs the read to fail");
    assert_ne!(
        error.code(),
        git2::ErrorCode::NotFound,
        "the test needs a failure that is not an absence: {error}",
    );
}
