use std::ffi::OsStr;

use super::terminal::terminal_git;
use crate::common::context::TestContext;

pub(crate) fn build_two_commit_ctx() -> (TestContext, String, String) {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_file("second.txt", "world")
        .with_commit("Second commit")
        .build();

    let repo = ctx.repo();
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    let second_oid = head.id().to_string();
    let first_oid = head.parent(0).unwrap().id().to_string();

    (ctx, first_oid, second_oid)
}

/// Two commits over `staged.txt` and `unstaged.txt`, each with an edit, one staged and one
/// not, and the first commit's oid. Only the second commit has `later.txt`.
pub(crate) fn with_a_staged_and_an_unstaged_edit() -> (TestContext, String) {
    let ctx = TestContext::builder()
        .with_file("staged.txt", "base")
        .with_file("unstaged.txt", "base")
        .with_commit("Initial commit")
        .with_file("later.txt", "later")
        .with_commit("Second commit")
        .build();
    let first = ctx.resolve_ref("HEAD~1").unwrap();
    std::fs::write(ctx.repo_path().join("staged.txt"), "staged edit").unwrap();
    ctx.stage_file("staged.txt").unwrap();
    std::fs::write(ctx.repo_path().join("unstaged.txt"), "unstaged edit").unwrap();

    (ctx, first)
}

/// Checks out a branch with no commit, as `git switch --orphan` makes one, and names the
/// commit left behind, which changed `f.txt`.
pub(crate) fn on_a_branch_with_no_commit() -> (TestContext, String) {
    let ctx = TestContext::builder()
        .with_file("f.txt", "base\n")
        .with_commit("Base")
        .with_file("f.txt", "side\n")
        .with_commit("Side change")
        .build();
    let side = ctx.resolve_ref("HEAD").unwrap();
    terminal_git(&ctx, &["switch", "--orphan", "empty"].map(OsStr::new));

    (ctx, side)
}
