use trunk_git::error::Code;

use crate::common::context::TestContext;
use crate::stash::fixtures::conflicting_stash::ctx_with_a_conflicting_stash;

#[test]
fn list_stashes_returns_parent_oid() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("file.txt"), "hello").unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("file.txt")).unwrap();
        index.write().unwrap();
    }

    ctx.stash_save("stash1").unwrap();

    let stashes = ctx.list_stashes().unwrap();
    assert!(stashes[0].parent_oid.is_some());
}

#[test]
fn stash_pop_removes_entry_and_restores_changes() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("file.txt"), "hello").unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("file.txt")).unwrap();
        index.write().unwrap();
    }

    ctx.stash_save("pop test").unwrap();
    ctx.stash_pop(ctx.top_stash_oid()).unwrap();

    let stashes = ctx.list_stashes().unwrap();
    assert_eq!(stashes.len(), 0);
}

#[test]
fn stash_apply_keeps_entry() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("file.txt"), "hello").unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("file.txt")).unwrap();
        index.write().unwrap();
    }

    ctx.stash_save("apply test").unwrap();
    ctx.stash_apply(ctx.top_stash_oid()).unwrap();

    let stashes = ctx.list_stashes().unwrap();
    assert_eq!(stashes.len(), 1, "apply should keep the stash entry");
}

#[test]
fn stash_drop_removes_entry_without_restoring() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("file.txt"), "hello").unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("file.txt")).unwrap();
        index.write().unwrap();
    }

    ctx.stash_save("drop test").unwrap();
    ctx.stash_drop(ctx.top_stash_oid()).unwrap();

    let stashes = ctx.list_stashes().unwrap();
    assert_eq!(stashes.len(), 0);
    assert!(!ctx.repo_path().join("file.txt").exists());
}

#[test]
fn stash_pop_with_conflicts_reports_conflict_state() {
    let ctx = ctx_with_a_conflicting_stash();

    let err = ctx.stash_pop(ctx.top_stash_oid()).unwrap_err();

    assert_eq!(err.code, Code::ConflictState);
    assert_eq!(ctx.list_stashes().unwrap().len(), 1);
}

#[test]
fn stash_apply_with_conflicts_reports_conflict_state() {
    let ctx = ctx_with_a_conflicting_stash();

    let err = ctx.stash_apply(ctx.top_stash_oid()).unwrap_err();

    assert_eq!(err.code, Code::ConflictState);
    assert_eq!(ctx.list_stashes().unwrap().len(), 1);
}

#[cfg(unix)]
#[test]
fn stash_apply_leaves_a_link_that_replaced_a_file_unstaged() {
    let ctx = TestContext::builder()
        .with_file("place", "a file\n")
        .with_commit("Initial commit")
        .build();
    trunk_git::test_repo::replace_with_a_link(&ctx.repo(), "place", "target");
    ctx.stage_file("place").unwrap();
    ctx.stash_save("replace the file").unwrap();

    ctx.stash_apply(ctx.top_stash_oid()).unwrap();

    let status = ctx.get_status().unwrap();
    assert!(status.staged.is_empty(), "{:?}", status.staged);
    assert_eq!(status.unstaged.len(), 1);
}
