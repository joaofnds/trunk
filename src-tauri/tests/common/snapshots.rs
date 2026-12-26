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
    repo.find_reference(&format!("refs/trunk/review-snapshots/{oid}"))
        .and_then(|mut pin| pin.delete())
        .unwrap();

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
