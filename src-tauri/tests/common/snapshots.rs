use trunk_git::commit_id::CommitId;
use trunk_git::test_repo::git;

use super::context::TestContext;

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

    git(ctx.repo_path(), &["gc", "--prune=now"]);

    let fresh = ctx.repo();
    assert!(
        fresh.find_commit(oid.oid()).is_err(),
        "the test needs the object gone, and gc kept {oid}",
    );
}
