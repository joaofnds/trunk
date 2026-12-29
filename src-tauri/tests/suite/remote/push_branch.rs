use trunk_git::error::Code;
use trunk_git::test_repo::git;
use trunk_lib::remote::Pushed;

use crate::remote::fixtures::remote::{bare_remote, commit_on_remote, has_branch, remote_tip};
use crate::remote::fixtures::repo::{damage_ref, local_tip, repo_with_release_branch};

#[test]
fn push_branch_publishes_a_branch_that_is_not_checked_out_and_tracks_it() {
    let context = repo_with_release_branch();

    context.remote().publish_branch("release").unwrap();

    let bare = bare_remote(&context, "origin");
    assert_eq!(remote_tip(&bare, "release"), local_tip(&context, "release"));
    let config = context.repo().config().unwrap().snapshot().unwrap();
    assert_eq!(config.get_str("branch.release.remote").unwrap(), "origin");
    assert_eq!(
        config.get_str("branch.release.merge").unwrap(),
        "refs/heads/release"
    );
}

#[test]
fn push_branch_sends_new_commits_to_the_upstream_it_tracks() {
    let context = repo_with_release_branch();
    let remote = context.remote();
    remote.publish_branch("release").unwrap();
    git(context.repo_path(), &["checkout", "--quiet", "release"]);
    context.write("release.txt", "more release work");
    git(
        context.repo_path(),
        &["commit", "-qam", "More release work"],
    );
    git(context.repo_path(), &["checkout", "--quiet", "main"]);

    let pushed = remote.push_branch("release").unwrap();

    let bare = bare_remote(&context, "origin");
    assert_eq!(pushed, Pushed::Something);
    assert_eq!(remote_tip(&bare, "release"), local_tip(&context, "release"));
}

#[test]
fn push_branch_refuses_a_branch_the_repository_does_not_have() {
    let context = repo_with_release_branch();

    let error = context.remote().push_branch("nope").unwrap_err();

    assert_eq!(error.code, Code::InvalidRef, "{}", error.message);
}

#[test]
fn push_branch_says_why_a_branch_cannot_be_read() {
    let context = repo_with_release_branch();
    damage_ref(&context, "refs/heads/release");

    let error = context.remote().push_branch("release").unwrap_err();

    assert_eq!(error.code, Code::GitError, "{}", error.message);
}

#[test]
fn push_branch_reports_a_remote_that_moved_on() {
    let context = repo_with_release_branch();
    let remote = context.remote();
    remote.publish_branch("release").unwrap();
    let bare = bare_remote(&context, "origin");
    commit_on_remote(&bare, "release", "theirs.txt", "theirs", "Their commit");

    let error = remote.push_branch("release").unwrap_err();

    assert_eq!(error.code, Code::NonFastForward, "{}", error.message);
}

#[test]
fn push_branch_asks_before_publishing_a_branch_that_tracks_nothing() {
    let context = repo_with_release_branch();

    let error = context.remote().push_branch("release").unwrap_err();

    assert_eq!(error.code, Code::NoUpstream, "{}", error.message);
    assert_eq!(
        error.message,
        "release does not track a branch on origin yet."
    );
    assert!(!has_branch(&bare_remote(&context, "origin"), "release"));
}

#[test]
fn push_branch_never_forces_the_branch_a_leading_plus_would_name() {
    let context = repo_with_release_branch();
    let remote = context.remote();
    remote.publish_branch("release").unwrap();
    let bare = bare_remote(&context, "origin");
    commit_on_remote(&bare, "release", "theirs.txt", "theirs", "Their commit");
    let theirs = remote_tip(&bare, "release");
    git(context.repo_path(), &["branch", "+release", "release"]);

    remote.publish_branch("+release").unwrap();

    assert_eq!(remote_tip(&bare, "release"), theirs);
    assert_eq!(
        remote_tip(&bare, "+release"),
        local_tip(&context, "+release")
    );
}

#[test]
fn push_branch_pushes_a_branch_that_shares_its_name_with_a_tag() {
    let context = repo_with_release_branch();
    git(context.repo_path(), &["tag", "release", "main"]);

    context.remote().publish_branch("release").unwrap();

    let bare = bare_remote(&context, "origin");
    assert_eq!(remote_tip(&bare, "release"), local_tip(&context, "release"));
}

#[test]
fn push_branch_sends_the_branch_to_its_differently_named_upstream_under_push_default_upstream() {
    let context = repo_with_release_branch();
    context.set_config(&[
        ("push.default", "upstream"),
        ("branch.release.remote", "origin"),
        ("branch.release.merge", "refs/heads/stable"),
    ]);

    context.remote().push_branch("release").unwrap();

    let bare = bare_remote(&context, "origin");
    assert_eq!(remote_tip(&bare, "stable"), local_tip(&context, "release"));
    assert!(!has_branch(&bare, "release"));
}
