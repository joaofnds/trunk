use trunk_git::error::Code;

use crate::branches::fixtures::branches::branch_with_two_commits_of_its_own;
use crate::branches::fixtures::config::{branch_config, owned, set_branch_config};
use crate::branches::fixtures::locks::{lock_branch, lock_config};
use crate::common::context::TestContext;

#[test]
fn renaming_a_branch_leaves_the_settings_of_a_branch_named_under_it() {
    let ctx = branch_with_two_commits_of_its_own();
    ctx.create_branch("feature.x", None).unwrap();
    ctx.checkout_branch("main").unwrap();
    set_branch_config(&ctx, "feature.x", &[("remote", "upstream")]);

    ctx.rename_branch("feature", "renamed").unwrap();

    assert_eq!(
        branch_config(&ctx, "feature.x"),
        [("remote", "upstream")].map(owned)
    );
    assert_eq!(branch_config(&ctx, "renamed.x"), []);
}

#[test]
fn a_rename_git_refuses_keeps_every_setting_under_the_old_name() {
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
    let _lock = lock_branch(&ctx, "renamed");

    let error = ctx.rename_branch("feature", "renamed").unwrap_err();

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
    assert_eq!(branch_config(&ctx, "renamed"), []);
}

#[test]
fn a_rename_the_config_refuses_leaves_the_branch_under_its_old_name() {
    let ctx = branch_with_two_commits_of_its_own();
    set_branch_config(&ctx, "feature", &[("remote", "origin")]);
    let _lock = lock_config(&ctx);

    let error = ctx.rename_branch("feature", "renamed").unwrap_err();

    assert_eq!(error.code, Code::GitLocked);
    ctx.assert_branch_exists("feature");
    ctx.assert_branch_not_exists("renamed");
    assert_eq!(
        branch_config(&ctx, "feature"),
        [("remote", "origin")].map(owned)
    );
}

#[test]
fn rename_branch_changes_name() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    ctx.create_branch("old-name", None).unwrap();
    ctx.checkout_branch("main").unwrap();

    let result = ctx.rename_branch("old-name", "new-name");
    assert!(
        result.is_ok(),
        "rename_branch should succeed: {:?}",
        result.err()
    );

    ctx.assert_branch_not_exists("old-name");
    ctx.assert_branch_exists("new-name");
}

#[test]
fn a_renamed_branch_keeps_its_settings() {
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

    ctx.rename_branch("feature", "renamed").unwrap();

    assert_eq!(
        branch_config(&ctx, "renamed"),
        [
            ("remote", "origin"),
            ("merge", "refs/heads/one"),
            ("merge", "refs/heads/two")
        ]
        .map(owned)
    );
    assert_eq!(branch_config(&ctx, "feature"), []);
}

#[test]
fn a_rename_to_a_name_git_makes_no_branch_with_is_refused() {
    let ctx = branch_with_two_commits_of_its_own();

    let error = ctx.rename_branch("feature", "-x").unwrap_err();

    assert_eq!(error.code, Code::InvalidBranchName);
    ctx.assert_branch_exists("feature");
}
