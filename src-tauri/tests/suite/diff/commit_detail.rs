use crate::common::context::TestContext;

fn stash_a_staged_file(ctx: &TestContext) -> String {
    std::fs::write(ctx.repo_path().join("file.txt"), "hello").unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("file.txt")).unwrap();
        index.write().unwrap();
    }
    ctx.stash_save("my stash").unwrap();

    ctx.top_stash_oid().to_string()
}

#[test]
fn commit_detail_returns_metadata() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    let repo = ctx.repo();
    let head_oid = repo.head().unwrap().target().unwrap().to_string();
    drop(repo);

    let detail = ctx
        .get_commit_detail(&head_oid)
        .expect("get_commit_detail failed");
    assert_eq!(detail.oid.len(), 40, "expected 40-char oid");
    assert_eq!(detail.short_oid.len(), 7, "expected 7-char short_oid");
    assert!(!detail.summary.is_empty(), "expected non-empty summary");
    assert!(
        !detail.author_name.is_empty(),
        "expected non-empty author_name"
    );
}

#[test]
fn commit_detail_carries_the_message_as_written() {
    let written = "Fix the parser\nfor empty rows\n\n  It dropped them.\n";
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit(written)
        .build();
    let head_oid = ctx.resolve_ref("HEAD").unwrap();

    let detail = ctx.get_commit_detail(&head_oid).unwrap();

    assert_eq!(detail.message, written);
}

#[test]
fn commit_detail_includes_committer_fields() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    let repo = ctx.repo();
    let head_oid = repo.head().unwrap().target().unwrap().to_string();
    drop(repo);

    let detail = ctx
        .get_commit_detail(&head_oid)
        .expect("get_commit_detail failed");
    assert!(
        !detail.committer_name.is_empty(),
        "expected non-empty committer_name"
    );
    assert!(
        !detail.committer_email.is_empty(),
        "expected non-empty committer_email"
    );
    assert!(
        detail.committer_timestamp > 0,
        "expected committer_timestamp > 0"
    );
}

#[test]
fn commit_detail_says_a_stash_is_a_stash() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();
    let stash = stash_a_staged_file(&ctx);

    let detail = ctx.get_commit_detail(&stash).unwrap();

    assert!(detail.is_stash);
}

#[test]
fn commit_detail_says_a_commit_a_stash_was_made_on_is_no_stash() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();
    let head_oid = ctx.resolve_ref("HEAD").unwrap();
    stash_a_staged_file(&ctx);

    let detail = ctx.get_commit_detail(&head_oid).unwrap();

    assert!(!detail.is_stash);
}

#[test]
fn reading_a_commit_detail_without_a_stash_writes_no_stash_log() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();
    let head_oid = ctx.resolve_ref("HEAD").unwrap();

    ctx.get_commit_detail(&head_oid).unwrap();

    assert!(!ctx.repo().path().join("logs/refs/stash").exists());
}
