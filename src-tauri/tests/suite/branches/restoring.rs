use trunk_git::error::Code;

use crate::branches::fixtures::branches::{branch_with_two_commits_of_its_own, force_branch};
use crate::branches::fixtures::config::{branch_config, owned, set_branch_config};
use crate::branches::fixtures::locks::{lock_branch, lock_config};
use crate::common::context::TestContext;

fn remove_object(ctx: &TestContext, oid: &str) {
    let (folder, file) = oid.split_at(2);
    std::fs::remove_file(ctx.repo().path().join("objects").join(folder).join(file)).unwrap();
}

#[test]
fn a_deleted_branch_is_restored_where_it_pointed() {
    let ctx = branch_with_two_commits_of_its_own();
    let tip = ctx.resolve_ref("feature").unwrap();
    let deleted = ctx.delete_branch("feature").unwrap();

    ctx.restore_branch(&deleted).unwrap();

    assert_eq!(ctx.resolve_ref("feature").unwrap(), tip);
}

#[test]
fn a_restored_branch_tracks_its_upstream_again() {
    let ctx = branch_with_two_commits_of_its_own();
    set_branch_config(
        &ctx,
        "feature",
        &[("remote", "origin"), ("merge", "refs/heads/feature")],
    );
    let deleted = ctx.delete_branch("feature").unwrap();

    ctx.restore_branch(&deleted).unwrap();

    assert_eq!(
        branch_config(&ctx, "feature"),
        [("remote", "origin"), ("merge", "refs/heads/feature")].map(owned)
    );
}

#[test]
fn a_restored_branch_keeps_every_value_of_a_repeated_setting() {
    let ctx = branch_with_two_commits_of_its_own();
    set_branch_config(
        &ctx,
        "feature",
        &[("merge", "refs/heads/one"), ("merge", "refs/heads/two")],
    );
    let deleted = ctx.delete_branch("feature").unwrap();

    ctx.restore_branch(&deleted).unwrap();

    assert_eq!(
        branch_config(&ctx, "feature"),
        [("merge", "refs/heads/one"), ("merge", "refs/heads/two")].map(owned)
    );
}

#[test]
fn a_restored_branch_takes_back_none_of_the_settings_of_a_branch_named_under_it() {
    let ctx = branch_with_two_commits_of_its_own();
    ctx.create_branch("feature.x", None).unwrap();
    ctx.checkout_branch("main").unwrap();
    set_branch_config(&ctx, "feature", &[("remote", "origin")]);
    set_branch_config(&ctx, "feature.x", &[("remote", "upstream")]);
    let deleted = ctx.delete_branch("feature").unwrap();

    ctx.restore_branch(&deleted).unwrap();

    assert_eq!(
        branch_config(&ctx, "feature"),
        [("remote", "origin")].map(owned)
    );
    assert_eq!(
        branch_config(&ctx, "feature.x"),
        [("remote", "upstream")].map(owned)
    );
}

#[test]
fn restore_leaves_a_branch_made_since_under_the_same_name_alone() {
    let ctx = branch_with_two_commits_of_its_own();
    set_branch_config(&ctx, "feature", &[("remote", "origin")]);
    let deleted = ctx.delete_branch("feature").unwrap();
    ctx.create_branch("feature", None).unwrap();
    ctx.checkout_branch("main").unwrap();
    set_branch_config(&ctx, "feature", &[("remote", "upstream")]);
    let remade = ctx.resolve_ref("feature").unwrap();

    let error = ctx.restore_branch(&deleted).unwrap_err();

    assert_eq!(error.code, Code::BranchExists);
    assert_eq!(ctx.resolve_ref("feature").unwrap(), remade);
    assert_eq!(
        branch_config(&ctx, "feature"),
        [("remote", "upstream")].map(owned)
    );
}

#[test]
fn restore_reports_a_name_a_branch_made_since_has_taken_a_folder_of() {
    let ctx = branch_with_two_commits_of_its_own();
    let deleted = ctx.delete_branch("feature").unwrap();
    ctx.create_branch("feature/x", None).unwrap();
    ctx.checkout_branch("main").unwrap();

    let error = ctx.restore_branch(&deleted).unwrap_err();

    assert_eq!(error.code, Code::BranchExists);
    ctx.assert_branch_not_exists("feature");
}

#[test]
fn restore_reports_a_commit_the_repository_no_longer_has() {
    let ctx = branch_with_two_commits_of_its_own();
    set_branch_config(&ctx, "feature", &[("remote", "origin")]);
    let deleted = ctx.delete_branch("feature").unwrap();
    remove_object(&ctx, &deleted.tip.to_string());

    let error = ctx.restore_branch(&deleted).unwrap_err();

    assert_eq!(error.code, Code::RestoreMissing);
    ctx.assert_branch_not_exists("feature");
    assert_eq!(branch_config(&ctx, "feature"), []);
}

#[test]
fn a_delete_already_undone_is_not_put_back_twice() {
    let ctx = branch_with_two_commits_of_its_own();
    let deleted = ctx.delete_branch("feature").unwrap();
    ctx.restore_branch(&deleted).unwrap();
    ctx.delete_branch("feature").unwrap();

    let error = ctx.restore_branch(&deleted).unwrap_err();

    assert_eq!(error.code, Code::RestoreMissing);
    ctx.assert_branch_not_exists("feature");
}

#[test]
fn a_delete_made_in_one_tab_is_not_put_back_through_another() {
    let mut ctx = branch_with_two_commits_of_its_own();
    ctx.create_branch("parked", None).unwrap();
    ctx.checkout_branch("main").unwrap();
    let linked = ctx.add_linked_worktree("wt", "parked");
    let deleted = ctx.delete_branch_in(&linked, "feature").unwrap();

    let error = ctx.restore_branch(&deleted).unwrap_err();

    assert_eq!(error.code, Code::RestoreMissing);
    ctx.assert_branch_not_exists("feature");
}

#[test]
fn each_delete_of_a_branch_is_put_back_with_the_settings_it_took() {
    let ctx = branch_with_two_commits_of_its_own();
    let tip = ctx.resolve_ref("feature").unwrap();
    set_branch_config(&ctx, "feature", &[("remote", "origin")]);
    let first = ctx.delete_branch("feature").unwrap();
    force_branch(&ctx, "feature", &tip);
    set_branch_config(&ctx, "feature", &[("remote", "upstream")]);
    ctx.delete_branch("feature").unwrap();

    ctx.restore_branch(&first).unwrap();

    assert_eq!(
        branch_config(&ctx, "feature"),
        [("remote", "origin")].map(owned)
    );
}

#[test]
fn restore_refuses_once_head_has_moved_since_undo_was_pressed() {
    let ctx = branch_with_two_commits_of_its_own();
    let deleted = ctx.delete_branch("feature").unwrap();
    let seen = ctx.resolve_ref("HEAD").unwrap();
    let moved_to = deleted.tip.oid();
    ctx.repo()
        .reference("refs/heads/main", moved_to, true, "moved meanwhile")
        .unwrap();

    let error = ctx
        .restore_branch_seen_at(&deleted, Some(&seen))
        .unwrap_err();

    assert_eq!(error.code, Code::UndoStale);
    ctx.assert_branch_not_exists("feature");
}

#[test]
fn a_branch_deleted_while_head_is_unborn_is_restored() {
    let ctx = branch_with_two_commits_of_its_own();
    ctx.repo().set_head("refs/heads/orphan").unwrap();
    let tip = ctx.resolve_ref("feature").unwrap();
    let deleted = ctx.delete_branch("feature").unwrap();

    ctx.restore_branch_seen_at(&deleted, None).unwrap();

    assert_eq!(deleted.head_oid, None);
    assert_eq!(ctx.resolve_ref("feature").unwrap(), tip);
}

#[test]
fn a_restore_after_a_redo_puts_back_the_settings_the_redo_took() {
    let ctx = branch_with_two_commits_of_its_own();
    set_branch_config(&ctx, "feature", &[("remote", "origin")]);
    let deleted = ctx.delete_branch("feature").unwrap();
    ctx.restore_branch(&deleted).unwrap();
    set_branch_config(&ctx, "feature", &[("merge", "refs/heads/feature")]);
    let again = ctx
        .redo_branch_delete("feature", &deleted.tip.to_string())
        .unwrap();

    ctx.restore_branch(&again).unwrap();

    assert_eq!(
        branch_config(&ctx, "feature"),
        [("remote", "origin"), ("merge", "refs/heads/feature")].map(owned)
    );
}

#[test]
fn a_restore_the_config_refuses_leaves_no_branch_and_can_be_tried_again() {
    let ctx = branch_with_two_commits_of_its_own();
    set_branch_config(&ctx, "feature", &[("remote", "origin")]);
    let deleted = ctx.delete_branch("feature").unwrap();
    let lock = lock_config(&ctx);

    let error = ctx.restore_branch(&deleted).unwrap_err();
    let left_behind = ctx
        .list_refs()
        .unwrap()
        .local
        .iter()
        .any(|b| b.name == "feature");
    drop(lock);
    ctx.restore_branch(&deleted).unwrap();

    assert_eq!(error.code, Code::GitLocked);
    assert!(!left_behind, "the refused restore left the branch behind");
    assert_eq!(
        branch_config(&ctx, "feature"),
        [("remote", "origin")].map(owned)
    );
}

#[test]
fn a_restore_a_folder_name_blocks_leaves_none_of_the_settings_it_wrote() {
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
    let deleted = ctx.delete_branch("feature").unwrap();
    ctx.create_branch("feature/x", None).unwrap();
    ctx.checkout_branch("main").unwrap();

    let error = ctx.restore_branch(&deleted).unwrap_err();

    assert_eq!(
        error.message,
        "A branch made since the delete has taken the name 'feature', so the deleted one was not restored"
    );
    assert_eq!(branch_config(&ctx, "feature"), []);
}

#[test]
fn a_restore_git_refuses_leaves_none_of_the_settings_it_wrote() {
    let ctx = branch_with_two_commits_of_its_own();
    set_branch_config(&ctx, "feature", &[("remote", "origin")]);
    let deleted = ctx.delete_branch("feature").unwrap();
    let _lock = lock_branch(&ctx, "feature");

    let error = ctx.restore_branch(&deleted).unwrap_err();

    assert_eq!(error.code, Code::GitLocked);
    assert_eq!(branch_config(&ctx, "feature"), []);
}
