use trunk_git::error::Code;
use trunk_git::test_repo::add_to_config;

use crate::branches::fixtures::branches::branch_with_two_commits_of_its_own;
use crate::branches::fixtures::config::{branch_config, owned, set_branch_config};
use crate::branches::fixtures::locks::{lock_branch, lock_config};
use crate::common::context::TestContext;

#[test]
fn delete_branch_removes_ref() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    // Create a branch, switch back to main, then delete it
    ctx.create_branch("to-delete", None).unwrap();
    ctx.checkout_branch("main").unwrap();

    let result = ctx.delete_branch("to-delete");
    assert!(
        result.is_ok(),
        "delete_branch should succeed: {:?}",
        result.err()
    );

    ctx.assert_branch_not_exists("to-delete");
}

#[test]
fn delete_head_branch_fails() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    // Try to delete main (which is HEAD)
    let result = ctx.delete_branch("main");
    assert!(result.is_err(), "deleting HEAD branch should fail");
    assert_eq!(result.unwrap_err().code, Code::CannotDeleteHead);
}

#[test]
fn delete_branch_reports_the_tip_it_deleted() {
    let ctx = branch_with_two_commits_of_its_own();
    let tip = ctx.resolve_ref("feature").unwrap();

    let deleted = ctx.delete_branch("feature").unwrap();

    assert_eq!(deleted.tip.to_string(), tip);
}

#[test]
fn delete_branch_reports_where_head_was() {
    let ctx = branch_with_two_commits_of_its_own();
    let head = ctx.resolve_ref("HEAD").unwrap();

    let deleted = ctx.delete_branch("feature").unwrap();

    assert_eq!(deleted.head_oid.map(|oid| oid.to_string()), Some(head));
}

#[test]
fn deleting_a_branch_leaves_the_settings_of_a_branch_named_under_it() {
    let ctx = branch_with_two_commits_of_its_own();
    ctx.create_branch("feature.x", None).unwrap();
    ctx.checkout_branch("main").unwrap();
    set_branch_config(&ctx, "feature.x", &[("remote", "upstream")]);

    ctx.delete_branch("feature").unwrap();

    assert_eq!(
        branch_config(&ctx, "feature.x"),
        [("remote", "upstream")].map(owned)
    );
}

#[test]
fn deleting_a_branch_reads_past_a_setting_with_no_value_elsewhere_in_the_config() {
    let ctx = branch_with_two_commits_of_its_own();
    add_to_config(&ctx.repo(), "[branch \"other\"]\n\tflag\n");

    ctx.delete_branch("feature").unwrap();

    ctx.assert_branch_not_exists("feature");
}

#[test]
fn a_setting_written_with_no_value_is_deleted_with_its_branch_and_restored_as_true() {
    let ctx = branch_with_two_commits_of_its_own();
    add_to_config(&ctx.repo(), "[branch \"feature\"]\n\tflag\n");

    let deleted = ctx.delete_branch("feature").unwrap();
    let after_delete = branch_config(&ctx, "feature");
    ctx.restore_branch(&deleted).unwrap();

    assert_eq!(after_delete, []);
    assert_eq!(
        branch_config(&ctx, "feature"),
        [("flag", "true")].map(owned)
    );
}

#[test]
fn a_delete_refuses_a_repeated_setting_written_once_with_no_value_and_changes_nothing() {
    let ctx = branch_with_two_commits_of_its_own();
    add_to_config(
        &ctx.repo(),
        "[branch \"feature\"]\n\tflag\n\tflag = false\n\tremote = origin\n",
    );

    let error = ctx.delete_branch("feature").unwrap_err();

    assert_eq!(error.code, Code::SettingsUnsupported);
    ctx.assert_branch_exists("feature");
    assert_eq!(
        branch_config(&ctx, "feature"),
        [("flag", "true"), ("flag", "false"), ("remote", "origin")].map(owned)
    );
}

#[test]
fn a_delete_the_config_refuses_leaves_the_branch_and_its_settings() {
    let ctx = branch_with_two_commits_of_its_own();
    set_branch_config(&ctx, "feature", &[("remote", "origin")]);
    let _lock = lock_config(&ctx);

    let error = ctx.delete_branch("feature").unwrap_err();

    assert_eq!(error.code, Code::GitLocked);
    ctx.assert_branch_exists("feature");
    assert_eq!(
        branch_config(&ctx, "feature"),
        [("remote", "origin")].map(owned)
    );
}

#[test]
fn a_delete_git_refuses_puts_back_every_setting_it_had_removed() {
    let ctx = branch_with_two_commits_of_its_own();
    set_branch_config(
        &ctx,
        "feature",
        &[
            ("remote", "origin"),
            ("merge", "refs/heads/one"),
            ("merge", "refs/heads/two"),
        ],
    );
    let _lock = lock_branch(&ctx, "feature");

    let error = ctx.delete_branch("feature").unwrap_err();

    assert_eq!(error.code, Code::GitLocked);
    ctx.assert_branch_exists("feature");
    assert_eq!(
        branch_config(&ctx, "feature"),
        [
            ("remote", "origin"),
            ("merge", "refs/heads/one"),
            ("merge", "refs/heads/two")
        ]
        .map(owned)
    );
}
