use trunk_git::error::Code;

use crate::common::context::TestContext;
use crate::remote::fixtures::remote::{bare_remote, remote_tip, track_upstream};

#[test]
fn push_is_refused_while_the_same_repo_has_an_op_running() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build();
    track_upstream(&ctx, "origin", "main");
    let remote = ctx.remote();
    remote.seed_running_op(ctx.path());

    let err = remote.push().unwrap_err();

    assert_eq!(err.code, Code::OpInProgress);
}

#[test]
fn push_proceeds_while_a_different_repo_has_an_op_running() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build();
    track_upstream(&ctx, "origin", "main");
    let other = TestContext::builder().build();
    let remote = ctx.remote();
    remote.seed_running_op(other.path());

    remote.push().unwrap();

    assert_eq!(
        remote_tip(&bare_remote(&ctx, "origin"), "main"),
        ctx.repo().head().unwrap().target().unwrap(),
        "one repo's running op must not hold another repo's push"
    );
}
