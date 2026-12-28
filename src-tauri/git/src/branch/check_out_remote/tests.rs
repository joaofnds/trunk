mod fixtures;
mod when_a_local_branch_has_its_name;

use fixtures::{remote_branch, upstream_of};

use super::check_out_remote;
use crate::error::Code;
use crate::ref_name::RefName;
use crate::test_repo::checkouts::REFUSING_EDITS;
use crate::test_repo::histories::{with_feature_fetched_as, with_topic_on};
use crate::test_repo::{branch, git, settings, told_of_the_failed_hook, unstage_everything};

#[test]
fn a_new_local_branch_tracks_it_and_an_unrelated_edit_is_carried() {
    let repository = with_topic_on("origin");
    repository.write("c", "edit");

    let name = check_out_remote(
        &repository.repo(),
        &remote_branch("origin/topic"),
        REFUSING_EDITS,
    )
    .unwrap();

    assert_eq!(name, branch("topic"));
    repository.assert_head_at("topic");
    assert_eq!(repository.id_of("topic"), repository.id_of("feature"));
    assert_eq!(upstream_of(&repository, "topic"), "origin/topic");
    repository.assert_file_content("a", "feature");
    repository.assert_file_content("c", "edit");
}

#[test]
fn a_local_branch_and_a_tag_of_its_short_name_do_not_stand_in_for_it() {
    let repository = with_topic_on("origin");
    git(repository.repo_path(), &["branch", "origin/topic"]);
    git(repository.repo_path(), &["tag", "origin/topic"]);

    check_out_remote(
        &repository.repo(),
        &remote_branch("origin/topic"),
        REFUSING_EDITS,
    )
    .unwrap();

    assert_eq!(
        repository.id_of("refs/heads/topic"),
        repository.id_of("refs/heads/feature")
    );
    assert_eq!(
        repository.branch_settings("topic"),
        settings([("remote", "origin"), ("merge", "refs/heads/topic")])
    );
}

#[test]
fn an_upstream_an_earlier_branch_of_that_name_left_is_replaced_and_its_other_settings_kept() {
    let repository = with_topic_on("origin");
    repository.add_branch_settings(
        "topic",
        &[
            ("merge", "refs/heads/old"),
            ("merge", "refs/heads/older"),
            ("rebase", "true"),
        ],
    );

    check_out_remote(
        &repository.repo(),
        &remote_branch("origin/topic"),
        REFUSING_EDITS,
    )
    .unwrap();

    assert_eq!(
        repository.branch_settings("topic"),
        settings([
            ("rebase", "true"),
            ("remote", "origin"),
            ("merge", "refs/heads/topic"),
        ])
    );
}

mod the_local_branch_is_named {
    use super::*;

    #[test]
    fn without_a_remote_name_that_holds_a_slash() {
        let repository = with_topic_on("my/fork");

        let name = check_out_remote(
            &repository.repo(),
            &remote_branch("my/fork/topic"),
            REFUSING_EDITS,
        )
        .unwrap();

        assert_eq!(name, branch("topic"));
        repository.assert_head_at("topic");
        assert_eq!(upstream_of(&repository, "topic"), "my/fork/topic");
    }

    #[test]
    fn as_a_renaming_refspec_wrote_it_while_it_tracks_the_name_on_the_remote() {
        let repository = with_feature_fetched_as(
            "refs/remotes/origin/topic",
            "origin",
            "+refs/heads/team/*:refs/remotes/origin/*",
        );

        let name = check_out_remote(
            &repository.repo(),
            &remote_branch("origin/topic"),
            REFUSING_EDITS,
        )
        .unwrap();

        assert_eq!(name, branch("topic"));
        assert_eq!(
            repository.branch_settings("topic"),
            settings([("remote", "origin"), ("merge", "refs/heads/team/topic")])
        );
        assert_eq!(upstream_of(&repository, "topic"), "origin/topic");
    }

    #[test]
    fn from_a_namespace_the_remote_is_not_named_after() {
        let repository = with_feature_fetched_as(
            "refs/remotes/upstream/topic",
            "up",
            "+refs/heads/*:refs/remotes/upstream/*",
        );

        let name = check_out_remote(
            &repository.repo(),
            &remote_branch("upstream/topic"),
            REFUSING_EDITS,
        )
        .unwrap();

        assert_eq!(name, branch("topic"));
        repository.assert_head_at("topic");
        assert_eq!(
            repository.branch_settings("topic"),
            settings([("remote", "up"), ("merge", "refs/heads/topic")])
        );
        assert_eq!(upstream_of(&repository, "topic"), "upstream/topic");
    }

    #[test]
    fn from_a_fetch_destination_written_without_refs() {
        let repository = with_feature_fetched_as(
            "refs/remotes/short/topic",
            "short",
            "+refs/heads/*:remotes/short/*",
        );

        let name = check_out_remote(
            &repository.repo(),
            &remote_branch("short/topic"),
            REFUSING_EDITS,
        )
        .unwrap();

        assert_eq!(name, branch("topic"));
        repository.assert_head_at("topic");
        assert_eq!(
            repository.branch_settings("topic"),
            settings([("remote", "short"), ("merge", "refs/heads/topic")])
        );
    }
}

mod makes_no_branch {
    use super::*;

    #[test]
    fn over_an_edit_it_would_overwrite() {
        let repository = with_topic_on("origin");
        repository.write("a", "edit");

        let refused = check_out_remote(
            &repository.repo(),
            &remote_branch("origin/topic"),
            REFUSING_EDITS,
        )
        .unwrap_err();

        assert_eq!(refused.code, Code::DirtyWorkdir);
        repository.assert_branch_not_exists("topic");
        repository.assert_head_at("main");
        repository.assert_file_content("a", "edit");
        assert_eq!(repository.branch_settings("topic"), []);
    }

    #[test]
    fn when_its_upstream_will_not_save() {
        let repository = with_topic_on("origin");
        let _writer = repository.hold_config();

        let refused = check_out_remote(
            &repository.repo(),
            &remote_branch("origin/topic"),
            REFUSING_EDITS,
        )
        .unwrap_err();

        assert_eq!(refused.code, Code::GitLocked);
        repository.assert_branch_not_exists("topic");
        repository.assert_head_at("main");
    }

    #[test]
    fn from_a_short_name() {
        let repository = with_topic_on("origin");
        let short = RefName("origin/topic".to_owned());

        let refused = check_out_remote(&repository.repo(), &short, REFUSING_EDITS).unwrap_err();

        assert_eq!(refused.code, Code::NotARemoteBranch);
        repository.assert_branch_not_exists("topic");
        repository.assert_head_at("main");
    }
}

#[test]
fn the_new_branch_still_tracks_it_when_the_post_checkout_hook_fails() {
    let repository = with_topic_on("origin");
    repository.fail_after_each_checkout();

    let told = check_out_remote(
        &repository.repo(),
        &remote_branch("origin/topic"),
        REFUSING_EDITS,
    )
    .unwrap_err();

    assert_eq!(told, told_of_the_failed_hook());
    repository.assert_head_at("topic");
    assert_eq!(upstream_of(&repository, "topic"), "origin/topic");
}

#[test]
fn head_moves_before_another_writer_reads_it() {
    let repository = with_topic_on("origin");

    repository
        .act_then_another_writer_at_release(
            |repo| unstage_everything(repo),
            || {
                check_out_remote(
                    &repository.repo(),
                    &remote_branch("origin/topic"),
                    REFUSING_EDITS,
                )
            },
        )
        .unwrap();

    assert_eq!(repository.paths_staged_over_head(), Vec::<String>::new());
}
