use trunk_git::error::Code;

use crate::branches::fixtures::branches::branch_with_two_commits_of_its_own;
use crate::common::context::TestContext;

#[test]
fn commits_only_on_counts_the_commits_no_other_ref_holds() {
    let ctx = branch_with_two_commits_of_its_own();

    assert_eq!(ctx.commits_only_on("feature").unwrap(), 2);
}

#[test]
fn commits_only_on_counts_none_once_another_branch_holds_them() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("a.txt", "a")
        .with_commit("Feature commit")
        .checkout("main")
        .merge("feature")
        .build();

    assert_eq!(ctx.commits_only_on("feature").unwrap(), 0);
}

#[test]
fn commits_only_on_counts_none_once_they_are_pushed() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("a.txt", "a")
        .with_commit("Feature commit")
        .with_remote("origin")
        .with_pushed("origin", "feature")
        .checkout("main")
        .build();

    assert_eq!(ctx.commits_only_on("feature").unwrap(), 0);
}

#[test]
fn commits_only_on_counts_none_a_tag_holds() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("a.txt", "a")
        .with_commit("Feature commit")
        .with_tag("v1")
        .checkout("main")
        .build();

    assert_eq!(ctx.commits_only_on("feature").unwrap(), 0);
}

#[test]
fn commits_only_on_counts_none_a_detached_head_holds() {
    let ctx = branch_with_two_commits_of_its_own();
    let tip = ctx.repo().revparse_single("feature").unwrap().id();
    ctx.repo().set_head_detached(tip).unwrap();

    assert_eq!(ctx.commits_only_on("feature").unwrap(), 0);
}

#[test]
fn commits_only_on_refuses_a_branch_the_repository_does_not_have() {
    let ctx = branch_with_two_commits_of_its_own();

    let error = ctx.commits_only_on("missing").unwrap_err();

    assert_eq!(error.code, Code::GitNotFound);
}
