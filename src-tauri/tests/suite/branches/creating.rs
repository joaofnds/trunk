use trunk_git::error::Code;

use crate::common::context::TestContext;

#[test]
fn create_branch_from_head() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    let result = ctx.create_branch("new-feat", None);
    assert!(result.is_ok(), "expected Ok when creating new-feat branch");

    ctx.assert_branch_exists("new-feat");
    ctx.assert_head_at("new-feat");
}

#[test]
fn a_branch_created_before_the_first_commit_is_the_one_that_commit_makes() {
    let ctx = TestContext::builder().build();

    ctx.create_branch("trunk", None).unwrap();

    let repo = ctx.repo();
    let head = repo.find_reference("HEAD").unwrap();
    assert_eq!(head.symbolic_target(), Ok(Some("refs/heads/trunk")));
}

#[test]
fn create_branch_duplicate_fails() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    let result = ctx.create_branch("main", None);
    assert!(
        result.is_err(),
        "expected Err when creating duplicate branch"
    );
    assert_eq!(
        result.unwrap_err().code,
        Code::BranchExists,
        "expected branch_exists code for duplicate branch"
    );
}

#[test]
fn create_branch_from_specific_oid() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    let first_oid = ctx.repo().head().unwrap().target().unwrap().to_string();

    std::fs::write(ctx.repo_path().join("extra.txt"), "content").unwrap();
    {
        let repo = ctx.repo();
        let sig = repo.signature().unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("extra.txt")).unwrap();
        index.write().unwrap();
        let tree_oid = index.write_tree().unwrap();
        let tree = repo.find_tree(tree_oid).unwrap();
        let parent = repo.head().unwrap().peel_to_commit().unwrap();
        repo.commit(
            Some("refs/heads/main"),
            &sig,
            &sig,
            "Second",
            &tree,
            &[&parent],
        )
        .unwrap();
    }

    let result = ctx.create_branch("from-first", Some(&first_oid));
    assert!(
        result.is_ok(),
        "create_branch from OID should succeed: {:?}",
        result.err()
    );

    let repo = ctx.repo();
    let branch = repo
        .find_branch("from-first", git2::BranchType::Local)
        .unwrap();
    let branch_oid = branch.get().target().unwrap().to_string();
    assert_eq!(
        branch_oid, first_oid,
        "branch should point at from_oid, not HEAD"
    );
}
