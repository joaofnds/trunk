use trunk_git::error::Code;
use trunk_git::test_repo::git;

use crate::common::context::TestContext;
use crate::remote::fixtures::remote::{bare_remote, remote_tip, track_upstream};

fn on_a_branch_the_remote_lacks() -> TestContext {
    TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("topic")
        .checkout("topic")
        .with_file("topic.txt", "topic work")
        .with_commit("Topic commit")
        .with_remote("origin")
        .build()
}

#[test]
fn publishing_a_branch_puts_it_on_the_remote_and_tracks_it() {
    let ctx = on_a_branch_the_remote_lacks();
    let remote = ctx.remote();

    remote.push_publish("origin", "topic").unwrap();

    assert_eq!(
        remote_tip(&bare_remote(&ctx, "origin"), "topic"),
        ctx.repo().head().unwrap().target().unwrap()
    );
    let config = ctx.repo().config().unwrap().snapshot().unwrap();
    assert_eq!(config.get_str("branch.topic.remote").unwrap(), "origin");
    assert_eq!(
        config.get_str("branch.topic.merge").unwrap(),
        "refs/heads/topic"
    );
}

#[test]
fn publishing_refuses_when_the_repo_left_the_confirmed_branch() {
    let ctx = on_a_branch_the_remote_lacks();
    git(ctx.repo_path(), &["checkout", "--quiet", "main"]);

    let result = ctx.remote().push_publish("origin", "topic");

    assert_eq!(result.unwrap_err().code, Code::PushTargetChanged);
    assert!(
        git2::Repository::open(bare_remote(&ctx, "origin"))
            .unwrap()
            .find_reference("refs/heads/topic")
            .is_err(),
        "a publish confirmed for topic must not push from another branch"
    );
}

#[test]
fn publishing_names_the_remote_when_only_the_remote_changed() {
    let ctx = on_a_branch_the_remote_lacks();

    let result = ctx.remote().push_publish("mirror", "topic");

    assert_eq!(
        result.unwrap_err().message,
        "You confirmed a push of topic to mirror, but it would now push topic to origin. Nothing was pushed."
    );
}

#[test]
fn publishing_names_both_the_branch_and_the_remote_when_both_changed() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("topic")
        .with_remote("origin")
        .with_remote("upstream")
        .build();
    track_upstream(&ctx, "upstream", "main");

    let result = ctx.remote().push_publish("origin", "topic");

    assert_eq!(
        result.unwrap_err().message,
        "You confirmed a push of topic to origin, but it would now push main to upstream. Nothing was pushed."
    );
}
