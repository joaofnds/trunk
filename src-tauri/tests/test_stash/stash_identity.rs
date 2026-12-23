//! `stash@{n}` is a position in a stack anything can renumber — a second window,
//! a terminal, or this app on another tab. A UI listing captured before the
//! renumbering names one stash and reaches another, and the toast still says
//! success.

use trunk_git::error::Code;

use crate::common::context::TestContext;

fn dirty(ctx: &TestContext, name: &str, content: &str) {
    std::fs::write(ctx.repo_path().join(name), content).unwrap();
    let repo = ctx.repo();
    let mut index = repo.index().unwrap();
    index.add_path(std::path::Path::new(name)).unwrap();
    index.write().unwrap();
}

#[test]
fn drop_removes_the_stash_the_caller_named_after_a_renumbering() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    dirty(&ctx, "target.txt", "target");
    ctx.stash_save("target").unwrap();
    dirty(&ctx, "keep.txt", "keep");
    ctx.stash_save("keep").unwrap();

    // What the UI listed: keep@{0}, target@{1}.
    let listed = ctx.list_stashes().unwrap();
    let target_oid = listed[1].oid;
    assert!(listed[1].message.contains("target"));

    // Another window stashes, and every index shifts by one.
    dirty(&ctx, "newer.txt", "newer");
    ctx.stash_save("newer").unwrap();

    ctx.stash_drop(target_oid).unwrap();

    let remaining: Vec<String> = ctx
        .list_stashes()
        .unwrap()
        .into_iter()
        .map(|s| s.message)
        .collect();
    assert_eq!(remaining.len(), 2);
    assert!(
        remaining.iter().any(|n| n.contains("keep")),
        "dropping `target` must leave `keep` alone, got {remaining:?}"
    );
    assert!(
        !remaining.iter().any(|n| n.contains("target")),
        "`target` should be gone, got {remaining:?}"
    );
}

#[test]
fn drop_refuses_a_stash_that_is_already_gone() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    dirty(&ctx, "gone.txt", "gone");
    ctx.stash_save("gone").unwrap();
    let oid = ctx.list_stashes().unwrap()[0].oid;
    ctx.stash_drop(oid).unwrap();

    let err = ctx.stash_drop(oid).unwrap_err();

    assert_eq!(err.code, Code::StashNotFound);
}
