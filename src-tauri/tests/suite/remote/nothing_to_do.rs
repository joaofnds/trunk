use trunk_git::operation::integration::Integration;
use trunk_git::test_repo::git;
use trunk_lib::remote::Pushed;

use crate::remote::fixtures::remote::{bare_remote, remote_tip, track_upstream};
use crate::remote::fixtures::repo::{local_tip, repo_on_main, repo_with_release_branch};

#[test]
fn push_sends_nothing_where_the_upstream_has_every_commit() {
    let context = repo_on_main();
    track_upstream(&context, "origin", "main");
    let remote = context.remote();
    remote.push().unwrap();

    let pushed = remote.push().unwrap();

    assert_eq!(pushed, Pushed::Nothing);
}

#[test]
fn push_branch_sends_nothing_where_the_upstream_has_every_commit() {
    let context = repo_with_release_branch();
    let remote = context.remote();
    remote.publish_branch("release").unwrap();

    let pushed = remote.push_branch("release").unwrap();

    assert_eq!(pushed, Pushed::Nothing);
}

#[test]
fn push_branch_sends_something_where_one_of_the_remotes_addresses_lacks_a_commit() {
    let context = repo_with_release_branch();
    let remote = context.remote();
    remote.publish_branch("release").unwrap();
    let second = context.repo_path().join("second.git");
    git2::Repository::init_bare(&second).unwrap();
    for address in [&second, &bare_remote(&context, "origin")] {
        git(
            context.repo_path(),
            &[
                "remote",
                "set-url",
                "--add",
                "--push",
                "origin",
                address.to_str().unwrap(),
            ],
        );
    }

    let pushed = remote.push_branch("release").unwrap();

    assert_eq!(pushed, Pushed::Something);
    assert_eq!(
        remote_tip(&second, "release"),
        local_tip(&context, "release")
    );
}

#[test]
fn push_tag_sends_nothing_where_the_remote_has_the_tag() {
    let context = repo_on_main();
    git(context.repo_path(), &["tag", "v1"]);
    let remote = context.remote();
    remote.push_tag("origin", "v1").unwrap();

    let pushed = remote.push_tag("origin", "v1").unwrap();

    assert_eq!(pushed, Pushed::Nothing);
}

#[test]
fn a_pull_that_finds_no_new_commits_is_up_to_date() {
    let context = repo_on_main();
    track_upstream(&context, "origin", "main");
    let remote = context.remote();
    remote.push().unwrap();

    let pulled = remote.pull(None).unwrap();

    assert_eq!(pulled.outcome, Integration::UpToDate);
}
