use trunk_git::error::Code;

use crate::common::context::TestContext;

#[test]
fn stash_save_creates_entry() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    // Create dirty state: write + stage a file
    std::fs::write(ctx.repo_path().join("file.txt"), "hello").unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("file.txt")).unwrap();
        index.write().unwrap();
    }

    ctx.stash_save("my stash").unwrap();

    let stashes = ctx.list_stashes().unwrap();
    assert_eq!(stashes.len(), 1);
    assert_eq!(stashes[0].label(), "stash@{0}");
}

#[test]
fn stash_save_with_empty_message_uses_default() {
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

    ctx.stash_save("").unwrap();

    let stashes = ctx.list_stashes().unwrap();
    assert_eq!(stashes.len(), 1);
    assert!(
        !stashes[0].message.is_empty(),
        "stash name should not be empty"
    );
}

#[test]
fn stash_save_on_clean_workdir_returns_error() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    let err = ctx.stash_save("test").unwrap_err();
    assert_eq!(err.code, Code::NothingToStash);
    assert_eq!(err.message, "Nothing to stash. Stage changes first.");
}

#[test]
fn stash_save_conflicted_index_returns_error() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "base")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "feature content")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .with_conflict("feature")
        .build();

    let err = ctx.stash_save("test").unwrap_err();
    assert_eq!(err.code, Code::ConflictedIndex);
    assert_eq!(ctx.list_stashes().unwrap().len(), 0);
}

#[test]
fn stash_save_unborn_branch_returns_error() {
    let ctx = TestContext::new_empty();

    let err = ctx.stash_save("test").unwrap_err();
    assert_eq!(err.code, Code::UnbornBranch);
}
