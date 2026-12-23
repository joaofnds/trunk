use trunk_git::error::Code;

use crate::common::context::TestContext;

#[test]
fn diff_commit_succeeds_for_head() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_file("README.md", "modified")
        .with_commit("Second commit")
        .build();

    let repo = ctx.repo();
    let head_oid = repo.head().unwrap().target().unwrap().to_string();
    drop(repo);

    let result = ctx.diff_commit_file(&head_oid, "README.md");
    assert!(result.is_ok(), "expected Ok, got: {result:?}");
}

#[test]
fn diff_commit_root_commit_shows_added_files() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    // Walk to find root commit (parent_count == 0)
    let repo = ctx.repo();
    let mut revwalk = repo.revwalk().unwrap();
    revwalk.push_head().unwrap();
    let root_oid = revwalk
        .filter_map(std::result::Result::ok)
        .find(|&id| repo.find_commit(id).is_ok_and(|c| c.parent_count() == 0))
        .expect("no root commit found");
    let root_oid_str = root_oid.to_string();
    drop(repo);

    let file_diffs = ctx
        .diff_commit_file(&root_oid_str, "README.md")
        .expect("diff_commit_file failed");
    assert!(
        !file_diffs.is_empty(),
        "expected non-empty file_diffs for root commit"
    );
}

#[test]
fn a_file_of_a_commit_that_does_not_exist_is_refused() {
    let ctx = TestContext::new_empty();

    let refused = ctx.diff_commit_file(&"0".repeat(40), "missing.rs");

    assert_eq!(
        refused.map_err(|error| error.code).err(),
        Some(Code::GitNotFound)
    );
}
