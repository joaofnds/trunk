use std::path::PathBuf;

use super::context::TestContext;
use trunk_git::commit_id::CommitId;

/// An outside actor's `git gc`: drop any keepalive ref Trunk holds the commit
/// with, then prune, and assert the object really is unreachable, since a gc
/// that kept it would make the caller's test vacuous.
///
/// git2 0.21 exposes no gc or prune API, so this shells out, as the other gc
/// tests in this suite do.
pub(crate) fn collect_the_object(ctx: &TestContext, oid: CommitId) {
    let repo = ctx.repo();
    trunk_review::snapshot::prune_snapshot_ref(&repo, oid.oid()).unwrap();

    let gc = std::process::Command::new("git")
        .args(["gc", "--prune=now"])
        .current_dir(ctx.repo_path())
        .output()
        .unwrap();
    assert!(gc.status.success(), "git gc failed: {gc:?}");

    let fresh = ctx.repo();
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
pub(crate) fn a_commit_impersonating_a_snapshot(ctx: &TestContext) -> CommitId {
    let impostor =
        git2::Signature::new("Trunk", "review@trunk.local", &git2::Time::new(0, 0)).unwrap();
    commit_on_head(
        ctx,
        Some("refs/remotes/origin/impostor"),
        &impostor,
        b"what the fetched commit says\n",
        "fetched from elsewhere",
    )
}

pub(crate) fn a_commit_off_every_branch(ctx: &TestContext) -> CommitId {
    let author = git2::Signature::new("Ada", "ada@example.com", &git2::Time::new(1, 0)).unwrap();
    commit_on_head(
        ctx,
        None,
        &author,
        b"what the rebase dropped\n",
        "rebased away",
    )
}

fn commit_on_head(
    ctx: &TestContext,
    update_ref: Option<&str>,
    author: &git2::Signature,
    a_txt: &[u8],
    message: &str,
) -> CommitId {
    let repo = ctx.repo();
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    let blob = repo.blob(a_txt).unwrap();
    let mut tree = repo.treebuilder(Some(&head.tree().unwrap())).unwrap();
    tree.insert("a.txt", blob, 0o100_644).unwrap();
    let tree = repo.find_tree(tree.write().unwrap()).unwrap();

    repo.commit(update_ref, author, author, message, &tree, &[&head])
        .unwrap()
        .into()
}

pub(crate) fn loose_object(ctx: &TestContext, oid: CommitId) -> PathBuf {
    let written = oid.to_string();

    ctx.repo_path()
        .join(".git/objects")
        .join(&written[..2])
        .join(&written[2..])
}

pub(crate) fn make_the_object_unreadable(ctx: &TestContext, oid: CommitId) {
    let loose = loose_object(ctx, oid);
    std::fs::remove_file(&loose).unwrap();
    std::fs::write(&loose, b"not a git object").unwrap();

    let fresh = ctx.repo();
    let error = fresh
        .find_commit(oid.oid())
        .expect_err("the test needs the read to fail");
    assert_ne!(
        error.code(),
        git2::ErrorCode::NotFound,
        "the test needs a failure that is not an absence: {error}",
    );
}
