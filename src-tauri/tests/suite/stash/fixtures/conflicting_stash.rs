use crate::common::context::TestContext;

// Both restore paths deliberately leave the conflicted paths in the worktree and
// keep the stash entry, so the user can resolve without losing the stash.

/// Stash `file.txt`, then commit different content over it, so restoring conflicts.
pub(crate) fn ctx_with_a_conflicting_stash() -> TestContext {
    let ctx = TestContext::builder()
        .with_file("file.txt", "base")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("file.txt"), "stashed content").unwrap();
    ctx.stage_file("file.txt").unwrap();
    ctx.stash_save("wip").unwrap();
    std::fs::write(ctx.repo_path().join("file.txt"), "committed content").unwrap();
    ctx.stage_file("file.txt").unwrap();
    ctx.create_commit("Diverging commit", None).unwrap();
    ctx
}
