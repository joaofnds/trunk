use trunk_git::error::Code;
use trunk_git::test_repo::git;
use trunk_lib::remote::Pushed;

use crate::remote::fixtures::remote::{bare_remote, commit_on_remote, has_branch, remote_tip};
use crate::remote::fixtures::repo::{damage_ref, local_tip, repo_with_release_branch};

#[test]
fn push_branch_publishes_a_branch_that_is_not_checked_out_and_tracks_it() {
    let ctx = repo_with_release_branch();

    ctx.remote().publish_branch("release").unwrap();

    let bare = bare_remote(&ctx, "origin");
    assert_eq!(remote_tip(&bare, "release"), local_tip(&ctx, "release"));
    let config = ctx.repo().config().unwrap().snapshot().unwrap();
    assert_eq!(config.get_str("branch.release.remote").unwrap(), "origin");
    assert_eq!(
        config.get_str("branch.release.merge").unwrap(),
        "refs/heads/release"
    );
}

#[test]
fn push_branch_sends_new_commits_to_the_upstream_it_tracks() {
    let ctx = repo_with_release_branch();
    let remote = ctx.remote();
    remote.publish_branch("release").unwrap();
    git(ctx.repo_path(), &["checkout", "--quiet", "release"]);
    ctx.write("release.txt", "more release work");
    git(ctx.repo_path(), &["commit", "-qam", "More release work"]);
    git(ctx.repo_path(), &["checkout", "--quiet", "main"]);

    let pushed = remote.push_branch("release").unwrap();

    let bare = bare_remote(&ctx, "origin");
    assert_eq!(pushed, Pushed::Something);
    assert_eq!(remote_tip(&bare, "release"), local_tip(&ctx, "release"));
}

#[test]
fn push_branch_refuses_a_branch_the_repository_does_not_have() {
    let ctx = repo_with_release_branch();

    let err = ctx.remote().push_branch("nope").unwrap_err();

    assert_eq!(err.code, Code::InvalidRef, "{}", err.message);
}

#[test]
fn push_branch_says_why_a_branch_cannot_be_read() {
    let ctx = repo_with_release_branch();
    damage_ref(&ctx, "refs/heads/release");

    let err = ctx.remote().push_branch("release").unwrap_err();

    assert_eq!(err.code, Code::GitError, "{}", err.message);
}

#[test]
fn push_branch_reports_a_remote_that_moved_on() {
    let ctx = repo_with_release_branch();
    let remote = ctx.remote();
    remote.publish_branch("release").unwrap();
    let bare = bare_remote(&ctx, "origin");
    commit_on_remote(&bare, "release", "theirs.txt", "theirs", "Their commit");

    let err = remote.push_branch("release").unwrap_err();

    assert_eq!(err.code, Code::NonFastForward, "{}", err.message);
}

#[test]
fn push_branch_asks_before_publishing_a_branch_that_tracks_nothing() {
    let ctx = repo_with_release_branch();

    let err = ctx.remote().push_branch("release").unwrap_err();

    assert_eq!(err.code, Code::NoUpstream, "{}", err.message);
    assert_eq!(
        err.message,
        "release does not track a branch on origin yet."
    );
    assert!(!has_branch(&bare_remote(&ctx, "origin"), "release"));
}

#[test]
fn push_branch_never_forces_the_branch_a_leading_plus_would_name() {
    let ctx = repo_with_release_branch();
    let remote = ctx.remote();
    remote.publish_branch("release").unwrap();
    let bare = bare_remote(&ctx, "origin");
    commit_on_remote(&bare, "release", "theirs.txt", "theirs", "Their commit");
    let theirs = remote_tip(&bare, "release");
    git(ctx.repo_path(), &["branch", "+release", "release"]);

    remote.publish_branch("+release").unwrap();

    assert_eq!(remote_tip(&bare, "release"), theirs);
    assert_eq!(remote_tip(&bare, "+release"), local_tip(&ctx, "+release"));
}

#[test]
fn push_branch_pushes_a_branch_that_shares_its_name_with_a_tag() {
    let ctx = repo_with_release_branch();
    git(ctx.repo_path(), &["tag", "release", "main"]);

    ctx.remote().publish_branch("release").unwrap();

    let bare = bare_remote(&ctx, "origin");
    assert_eq!(remote_tip(&bare, "release"), local_tip(&ctx, "release"));
}

#[test]
fn push_branch_sends_the_branch_to_its_differently_named_upstream_under_push_default_upstream() {
    let ctx = repo_with_release_branch();
    ctx.set_config(&[
        ("push.default", "upstream"),
        ("branch.release.remote", "origin"),
        ("branch.release.merge", "refs/heads/stable"),
    ]);

    ctx.remote().push_branch("release").unwrap();

    let bare = bare_remote(&ctx, "origin");
    assert_eq!(remote_tip(&bare, "stable"), local_tip(&ctx, "release"));
    assert!(!has_branch(&bare, "release"));
}
