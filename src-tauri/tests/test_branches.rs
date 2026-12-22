mod common;

use common::context::TestContext;
use trunk_git::error::Code;
use trunk_lib::state::OpenRepos;

#[test]
fn list_refs_returns_local_branches() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    let refs = ctx.list_refs().expect("list_refs failed");

    assert!(!refs.local.is_empty(), "expected at least 1 local branch");
    let main = refs
        .local
        .iter()
        .find(|b| b.name == "main")
        .expect("expected main branch");
    assert!(main.is_head, "expected main branch to be HEAD");
}

#[test]
fn list_refs_hides_remote_head() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();
    let repo = ctx.repo();
    let head = repo.head().unwrap().target().unwrap();
    repo.reference("refs/remotes/origin/main", head, false, "fetch")
        .unwrap();
    repo.reference_symbolic(
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/main",
        false,
        "clone",
    )
    .unwrap();

    let refs = ctx.list_refs().expect("list_refs failed");

    let names: Vec<&str> = refs.remote.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, ["origin/main"]);
}

#[test]
fn list_refs_head_flag_tracks_current_branch() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_branch("feat")
        .build();

    ctx.checkout_branch("feat").unwrap();

    let refs = ctx.list_refs().expect("list_refs failed");

    let feat = refs
        .local
        .iter()
        .find(|b| b.name == "feat")
        .expect("expected feat branch");
    assert!(feat.is_head, "expected feat branch to be HEAD");

    let main = refs
        .local
        .iter()
        .find(|b| b.name == "main")
        .expect("expected main branch");
    assert!(!main.is_head, "expected main branch NOT to be HEAD");
}

/// `main` holds `a`, `b` and `c` at "base"; `feat` changes `a` and `b`.
fn repo_where_feat_changes_a_and_b() -> TestContext {
    TestContext::builder()
        .with_file("a", "base")
        .with_file("b", "base")
        .with_file("c", "base")
        .with_commit("Initial commit")
        .with_branch("feat")
        .checkout("feat")
        .with_file("a", "feat")
        .with_file("b", "feat")
        .with_commit("Feature edit")
        .checkout("main")
        .build()
}

#[test]
fn checkout_carries_an_unrelated_edit_onto_the_branch() {
    let ctx = repo_where_feat_changes_a_and_b();
    std::fs::write(ctx.repo_path().join("c"), "edit").unwrap();

    ctx.checkout_branch("feat").unwrap();

    ctx.assert_head_at("feat");
    ctx.assert_file_content("a", "feat");
    ctx.assert_file_content("c", "edit");
}

#[test]
fn checkout_of_a_branch_a_linked_worktree_holds_leaves_this_worktree_untouched() {
    let ctx = repo_where_feat_changes_a_and_b();
    let holder = ctx.add_linked_worktree("wt", "feat");

    let error = ctx.checkout_branch("feat").unwrap_err();

    assert_eq!(error.code, Code::BranchInWorktree);
    assert!(
        error.message.contains(&holder.display().to_string()),
        "the refusal names where the branch is checked out: {}",
        error.message
    );
    ctx.assert_head_at("main");
    ctx.assert_file_content("a", "base");
    ctx.assert_file_content("b", "base");
}

#[test]
fn checkout_of_a_branch_a_linked_worktree_is_bisecting_leaves_this_worktree_untouched() {
    let ctx = repo_where_feat_changes_a_and_b();
    ctx.add_linked_worktree("wt", "feat");
    let admin = ctx.repo().path().join("worktrees").join("wt");
    let feat = ctx.repo().revparse_single("feat").unwrap().id();
    std::fs::write(admin.join("HEAD"), format!("{feat}\n")).unwrap();
    std::fs::write(admin.join("BISECT_START"), "feat\n").unwrap();

    let error = ctx.checkout_branch("feat").unwrap_err();

    assert_eq!(error.code, Code::BranchInWorktree);
    ctx.assert_head_at("main");
    ctx.assert_file_content("a", "base");
}

#[test]
fn checkout_in_a_linked_worktree_of_the_main_worktrees_branch_leaves_it_untouched() {
    let mut ctx = repo_where_feat_changes_a_and_b();
    let linked = ctx.add_linked_worktree("wt", "feat");

    let error = ctx.checkout_branch_in(&linked, "main").unwrap_err();

    assert_eq!(error.code, Code::BranchInWorktree);
    let wt = git2::Repository::open(&linked).unwrap();
    assert_eq!(wt.head().unwrap().shorthand().ok(), Some("feat"));
    assert_eq!(std::fs::read_to_string(linked.join("a")).unwrap(), "feat");
}

/// The guard skips the worktree asking, so a worktree re-checking out the branch
/// it already holds is not refused as if someone else held it.
#[test]
fn a_worktree_may_check_out_the_branch_it_holds() {
    let mut ctx = repo_where_feat_changes_a_and_b();
    let linked = ctx.add_linked_worktree("wt", "feat");

    ctx.checkout_branch("main").unwrap();
    ctx.checkout_branch_in(&linked, "feat").unwrap();

    ctx.assert_head_at("main");
    let wt = git2::Repository::open(&linked).unwrap();
    assert_eq!(wt.head().unwrap().shorthand().ok(), Some("feat"));
}

#[test]
fn checkout_clean_workdir_succeeds() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_branch("next")
        .build();

    let result = ctx.checkout_branch("next");
    assert!(result.is_ok(), "expected Ok for clean workdir checkout");

    ctx.assert_head_at("next");
}

#[test]
fn create_branch_from_head() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    let result = ctx.create_branch("new-feat", None);
    assert!(result.is_ok(), "expected Ok when creating new-feat branch");

    ctx.assert_branch_exists("new-feat");
    ctx.assert_head_at("new-feat");
}

#[test]
fn create_branch_duplicate_fails() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    // "main" already exists
    let result = ctx.create_branch("main", None);
    assert!(
        result.is_err(),
        "expected Err when creating duplicate branch"
    );
    assert_eq!(
        result.unwrap_err().code,
        Code::BranchExists,
        "expected branch_exists code for duplicate branch"
    );
}

#[test]
fn checkout_branch_blocked_by_local_edits_reports_dirty_workdir() {
    let ctx = TestContext::builder()
        .with_file("README.md", "base")
        .with_commit("Initial commit")
        .with_branch("feat")
        .checkout("feat")
        .with_file("README.md", "feature side")
        .with_commit("Feature edit")
        .checkout("main")
        .build();

    std::fs::write(ctx.repo_path().join("README.md"), "local edit").unwrap();

    let err = ctx.checkout_branch("feat").unwrap_err();

    assert_eq!(err.code, Code::DirtyWorkdir);
}

#[test]
fn create_branch_from_specific_oid() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    // Get the first commit OID, then create a second commit
    let first_oid = ctx.repo().head().unwrap().target().unwrap().to_string();

    // Add a second commit by writing a file and creating a commit via the repo directly
    std::fs::write(ctx.repo_path().join("extra.txt"), "content").unwrap();
    {
        let repo = ctx.repo();
        let sig = repo.signature().unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("extra.txt")).unwrap();
        index.write().unwrap();
        let tree_oid = index.write_tree().unwrap();
        let tree = repo.find_tree(tree_oid).unwrap();
        let parent = repo.head().unwrap().peel_to_commit().unwrap();
        repo.commit(
            Some("refs/heads/main"),
            &sig,
            &sig,
            "Second",
            &tree,
            &[&parent],
        )
        .unwrap();
    }

    let result = ctx.create_branch("from-first", Some(&first_oid));
    assert!(
        result.is_ok(),
        "create_branch from OID should succeed: {:?}",
        result.err()
    );

    // Verify the branch points at the first commit
    let repo = ctx.repo();
    let branch = repo
        .find_branch("from-first", git2::BranchType::Local)
        .unwrap();
    let branch_oid = branch.get().target().unwrap().to_string();
    assert_eq!(
        branch_oid, first_oid,
        "branch should point at from_oid, not HEAD"
    );
}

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

    assert_eq!(deleted.tip, tip);
}

#[test]
fn delete_branch_reports_where_head_was() {
    let ctx = branch_with_two_commits_of_its_own();
    let head = ctx.resolve_ref("HEAD").unwrap();

    let deleted = ctx.delete_branch("feature").unwrap();

    assert_eq!(deleted.head_oid.as_deref(), Some(head.as_str()));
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
    remove_object(&ctx, &deleted.tip);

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
    let moved_to = git2::Oid::from_str(&deleted.tip).unwrap();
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
    let again = ctx.redo_branch_delete("feature", &deleted.tip).unwrap();

    ctx.restore_branch(&again).unwrap();

    assert_eq!(
        branch_config(&ctx, "feature"),
        [("remote", "origin"), ("merge", "refs/heads/feature")].map(owned)
    );
}

#[test]
fn deleting_a_branch_reads_past_a_setting_with_no_value_elsewhere_in_the_config() {
    let ctx = branch_with_two_commits_of_its_own();
    append_config(&ctx, "[branch \"other\"]\n\tflag\n");

    ctx.delete_branch("feature").unwrap();

    ctx.assert_branch_not_exists("feature");
}

#[test]
fn a_setting_written_with_no_value_is_deleted_with_its_branch_and_restored_as_true() {
    let ctx = branch_with_two_commits_of_its_own();
    append_config(&ctx, "[branch \"feature\"]\n\tflag\n");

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
    append_config(
        &ctx,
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
fn redoing_a_delete_deletes_the_restored_branch_again() {
    let ctx = branch_with_two_commits_of_its_own();
    let deleted = ctx.delete_branch("feature").unwrap();
    ctx.restore_branch(&deleted).unwrap();

    let again = ctx.redo_branch_delete("feature", &deleted.tip).unwrap();

    ctx.assert_branch_not_exists("feature");
    assert_eq!(again.tip, deleted.tip);
}

#[test]
fn redo_keeps_a_branch_that_moved_since_the_undo() {
    let ctx = branch_with_two_commits_of_its_own();
    let deleted = ctx.delete_branch("feature").unwrap();
    ctx.restore_branch(&deleted).unwrap();
    let main = ctx.resolve_ref("main").unwrap();
    force_branch(&ctx, "feature", &main);

    let error = ctx.redo_branch_delete("feature", &deleted.tip).unwrap_err();

    assert_eq!(error.code, Code::RedoStale);
    assert_eq!(ctx.resolve_ref("feature").unwrap(), main);
}

#[test]
fn redo_keeps_a_restored_branch_the_user_has_since_checked_out() {
    let ctx = branch_with_two_commits_of_its_own();
    let deleted = ctx.delete_branch("feature").unwrap();
    ctx.restore_branch(&deleted).unwrap();
    ctx.checkout_branch("feature").unwrap();

    let error = ctx.redo_branch_delete("feature", &deleted.tip).unwrap_err();

    assert_eq!(error.code, Code::CannotDeleteHead);
    assert_eq!(ctx.resolve_ref("feature").unwrap(), deleted.tip);
}

#[test]
fn redo_reports_a_branch_that_is_already_gone() {
    let ctx = branch_with_two_commits_of_its_own();
    let deleted = ctx.delete_branch("feature").unwrap();

    let error = ctx.redo_branch_delete("feature", &deleted.tip).unwrap_err();

    assert_eq!(error.code, Code::RedoMissing);
}

fn set_branch_config(ctx: &TestContext, branch: &str, entries: &[(&str, &str)]) {
    let mut config = ctx
        .repo()
        .config()
        .unwrap()
        .open_level(git2::ConfigLevel::Local)
        .unwrap();
    for (variable, value) in entries {
        config
            .set_multivar(&format!("branch.{branch}.{variable}"), "^$", value)
            .unwrap();
    }
}

// Read through git itself, which places a variable in the subsection between the
// first and the last dot, rather than through libgit2 as the code under test does.
fn branch_config(ctx: &TestContext, branch: &str) -> Vec<(String, String)> {
    let output = std::process::Command::new("git")
        .args(["config", "--local", "--list"])
        .current_dir(ctx.path())
        .output()
        .unwrap();
    assert!(output.status.success(), "git config --list failed");
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .filter_map(|line| {
            let (name, value) = line.split_once('=').unwrap_or((line, "true"));
            let (section_and_subsection, variable) = name.rsplit_once('.')?;
            let subsection = section_and_subsection.strip_prefix("branch.")?;
            (subsection == branch).then(|| (variable.to_owned(), value.to_owned()))
        })
        .collect()
}

fn append_config(ctx: &TestContext, text: &str) {
    use std::io::Write;
    let path = std::path::Path::new(ctx.path()).join(".git").join("config");
    let mut file = std::fs::OpenOptions::new().append(true).open(path).unwrap();
    file.write_all(text.as_bytes()).unwrap();
}

/// Holds `.git/config.lock`, as another git process writing the config does, until
/// dropped.
fn lock_config(ctx: &TestContext) -> LockFile {
    lock(ctx, "config")
}

/// Holds the lock on branch `name`, as another git process moving it does, until
/// dropped.
fn lock_branch(ctx: &TestContext, name: &str) -> LockFile {
    lock(ctx, &format!("refs/heads/{name}"))
}

fn lock(ctx: &TestContext, file: &str) -> LockFile {
    let path = ctx.repo().path().join(format!("{file}.lock"));
    std::fs::write(&path, "").unwrap();
    LockFile(path)
}

struct LockFile(std::path::PathBuf);

impl Drop for LockFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn remove_object(ctx: &TestContext, oid: &str) {
    let (folder, file) = oid.split_at(2);
    std::fs::remove_file(ctx.repo().path().join("objects").join(folder).join(file)).unwrap();
}

fn owned((variable, value): (&str, &str)) -> (String, String) {
    (variable.to_owned(), value.to_owned())
}

fn force_branch(ctx: &TestContext, branch: &str, oid: &str) {
    let repo = ctx.repo();
    let commit = repo.find_commit(git2::Oid::from_str(oid).unwrap()).unwrap();
    repo.branch(branch, &commit, true).unwrap();
}

fn branch_with_two_commits_of_its_own() -> TestContext {
    TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("a.txt", "a")
        .with_commit("First feature commit")
        .with_file("b.txt", "b")
        .with_commit("Second feature commit")
        .checkout("main")
        .build()
}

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

mod creating_a_branch_over_uncommitted_changes {
    use super::*;

    fn edit(ctx: &TestContext, file: &str, content: &str) {
        std::fs::write(ctx.repo_path().join(file), content).unwrap();
    }

    fn stage(ctx: &TestContext, file: &str) {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new(file)).unwrap();
        index.write().unwrap();
    }

    fn index_tree(ctx: &TestContext) -> git2::Oid {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.write_tree().unwrap()
    }

    fn lock_files(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
        let mut found = Vec::new();
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                found.extend(lock_files(&path));
            } else if path.extension().is_some_and(|ext| ext == "lock") {
                found.push(path);
            }
        }
        found
    }

    /// Nothing moved: HEAD on main, `a` and `b` as main holds them, `c` keeping its
    /// edit, the index as it was, and no ref lock left behind.
    fn assert_refused_untouched(ctx: &TestContext, index_before: git2::Oid) {
        ctx.assert_head_at("main");
        ctx.assert_file_content("b", "base");
        ctx.assert_file_content("c", "edit");
        assert_eq!(index_tree(ctx), index_before, "the index moved");
        assert_eq!(
            lock_files(&ctx.repo_path().join(".git")),
            Vec::<std::path::PathBuf>::new()
        );
    }

    #[test]
    fn checks_out_a_new_branch_at_head_keeping_an_unstaged_edit() {
        let ctx = repo_where_feat_changes_a_and_b();
        edit(&ctx, "c", "edit");

        ctx.create_branch("topic", None).unwrap();

        ctx.assert_head_at("topic");
        ctx.assert_file_content("c", "edit");
        ctx.assert_file_unstaged("c");
    }

    #[test]
    fn checks_out_a_new_branch_at_head_keeping_a_staged_edit() {
        let ctx = repo_where_feat_changes_a_and_b();
        edit(&ctx, "c", "edit");
        stage(&ctx, "c");

        ctx.create_branch("topic", None).unwrap();

        ctx.assert_head_at("topic");
        ctx.assert_file_staged("c");
    }

    #[test]
    fn checks_out_a_new_branch_at_another_commit_writing_its_files_and_keeping_the_edit() {
        let ctx = repo_where_feat_changes_a_and_b();
        let feat = ctx.resolve_ref("feat").unwrap();
        edit(&ctx, "c", "edit");

        ctx.create_branch("topic", Some(&feat)).unwrap();

        ctx.assert_head_at("topic");
        ctx.assert_file_content("a", "feat");
        ctx.assert_file_content("b", "feat");
        ctx.assert_file_content("c", "edit");
    }

    #[test]
    fn refuses_an_edit_the_target_would_overwrite_and_creates_nothing() {
        let ctx = repo_where_feat_changes_a_and_b();
        let feat = ctx.resolve_ref("feat").unwrap();
        edit(&ctx, "a", "edit");

        let err = ctx.create_branch("topic", Some(&feat)).unwrap_err();

        assert_eq!(err.code, Code::DirtyWorkdir);
        ctx.assert_branch_not_exists("topic");
        ctx.assert_head_at("main");
        ctx.assert_file_content("a", "edit");
        ctx.assert_file_content("b", "base");
    }

    #[test]
    fn refuses_an_untracked_file_the_target_would_overwrite_and_creates_nothing() {
        let ctx = TestContext::builder()
            .with_file("a", "base")
            .with_commit("Initial commit")
            .with_branch("feat")
            .checkout("feat")
            .with_file("d", "feat")
            .with_commit("Add d")
            .checkout("main")
            .build();
        let feat = ctx.resolve_ref("feat").unwrap();
        edit(&ctx, "d", "untracked");

        let err = ctx.create_branch("topic", Some(&feat)).unwrap_err();

        assert_eq!(err.code, Code::DirtyWorkdir);
        ctx.assert_branch_not_exists("topic");
        ctx.assert_head_at("main");
        ctx.assert_file_content("d", "untracked");
    }

    mod refuses_a_name_before_the_tree_moves {
        use super::*;
        use trunk_git::error::{Code, TrunkError};

        fn refused(
            name: &str,
            existing: Option<&str>,
            conflict: bool,
        ) -> (TestContext, TrunkError) {
            let ctx = repo_where_feat_changes_a_and_b();
            if let Some(existing) = existing {
                let repo = ctx.repo();
                let head = repo.head().unwrap().peel_to_commit().unwrap();
                repo.branch(existing, &head, false).unwrap();
            }
            let feat = ctx.resolve_ref("feat").unwrap();
            edit(&ctx, "c", "edit");
            if conflict {
                edit(&ctx, "a", "edit");
            }
            let index_before = index_tree(&ctx);

            let err = ctx.create_branch(name, Some(&feat)).unwrap_err();

            assert_refused_untouched(&ctx, index_before);
            (ctx, err)
        }

        #[test]
        fn when_a_branch_holds_the_name_as_a_directory() {
            let (ctx, err) = refused("feat/x", None, false);
            ctx.assert_branch_not_exists("feat/x");
            ctx.assert_file_content("a", "base");
            assert_eq!(err.code, Code::BranchExists);
            assert!(err.message.contains("'feat'"), "{}", err.message);
        }

        /// On a case-insensitive filesystem `Feat/x` needs the directory that the file
        /// `feat` already takes, so the refusal names `feat` rather than a path.
        #[test]
        fn when_a_branch_differing_in_case_holds_the_name_as_a_directory() {
            let ctx = repo_where_feat_changes_a_and_b();
            ctx.repo()
                .config()
                .unwrap()
                .set_bool("core.ignorecase", true)
                .unwrap();
            let feat = ctx.resolve_ref("feat").unwrap();

            let err = ctx.create_branch("Feat/x", Some(&feat)).unwrap_err();

            assert_eq!(err.code, Code::BranchExists);
            assert!(err.message.contains("'feat'"), "{}", err.message);
            ctx.assert_file_content("a", "base");
        }

        #[test]
        fn when_the_name_is_a_directory_of_branches() {
            let (ctx, err) = refused("x", Some("x/y"), false);
            ctx.assert_branch_not_exists("x");
            ctx.assert_file_content("a", "base");
            assert_eq!(err.code, Code::BranchExists);
            assert!(err.message.contains("'x/y'"), "{}", err.message);
        }

        #[test]
        fn when_the_name_is_invalid() {
            let (ctx, err) = refused("bad..name", None, false);
            assert_eq!(err.code, Code::InvalidBranchName);
            ctx.assert_file_content("a", "base");
        }

        #[test]
        fn when_the_name_is_taken_on_a_conflicting_tree() {
            let (ctx, err) = refused("feat", None, true);
            assert_eq!(err.code, Code::BranchExists);
            ctx.assert_file_content("a", "edit");
        }
    }
}

#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn list_refs_ahead_behind_tracking() {
    // Create a repo with a local branch ahead of its tracking remote branch
    let remote_dir = tempfile::tempdir().unwrap();
    let bare = git2::Repository::init_bare(remote_dir.path()).unwrap();

    // Create initial commit in bare repo
    {
        let sig = git2::Signature::now("Test", "test@example.com").unwrap();
        let tree_oid = bare.treebuilder(None).unwrap().write().unwrap();
        let tree = bare.find_tree(tree_oid).unwrap();
        bare.commit(Some("refs/heads/main"), &sig, &sig, "init", &tree, &[])
            .unwrap();
    }

    // Clone into working repo
    let work_dir = tempfile::tempdir().unwrap();
    let fetch_opts = git2::FetchOptions::new();
    let repo = git2::build::RepoBuilder::new()
        .branch("main")
        .fetch_options(fetch_opts)
        .clone(remote_dir.path().to_str().unwrap(), work_dir.path())
        .unwrap();

    // Make a local commit so main is ahead by 1
    {
        let sig = git2::Signature::now("Test", "test@example.com").unwrap();
        std::fs::write(work_dir.path().join("file.txt"), "content").unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("file.txt")).unwrap();
        index.write().unwrap();
        let tree_oid = index.write_tree().unwrap();
        let tree = repo.find_tree(tree_oid).unwrap();
        let parent = repo
            .find_commit(repo.head().unwrap().target().unwrap())
            .unwrap();
        repo.commit(
            Some("refs/heads/main"),
            &sig,
            &sig,
            "local",
            &tree,
            &[&parent],
        )
        .unwrap();
    }

    // Build a manual TestContext for the cloned repo
    let path = work_dir.path().to_string_lossy().to_string();
    let state_map = OpenRepos::from_iter([(path.clone(), work_dir.path().to_path_buf())]);

    let refs = trunk_lib::commands::branches::list_refs_inner(&path, &state_map)
        .expect("list_refs_inner failed");
    let main = refs
        .local
        .iter()
        .find(|b| b.name == "main")
        .expect("expected main branch");

    assert!(
        main.upstream.is_some(),
        "main should have upstream tracking"
    );
    assert_eq!(main.ahead, 1, "main should be 1 ahead of remote");
    assert_eq!(main.behind, 0, "main should be 0 behind remote");
}

#[test]
fn resolve_ref_returns_oid_for_valid_branch() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    let expected_oid = ctx
        .repo()
        .head()
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .id()
        .to_string();

    let result = ctx.resolve_ref("main");
    assert!(
        result.is_ok(),
        "resolve_ref should succeed for valid branch"
    );
    assert_eq!(
        result.unwrap(),
        expected_oid,
        "resolved OID should match the branch tip commit"
    );
}

#[test]
fn resolve_ref_fails_for_nonexistent_ref() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    let result = ctx.resolve_ref("refs/heads/nonexistent");
    assert!(
        result.is_err(),
        "resolve_ref should fail for nonexistent ref"
    );
}

mod deleting_a_branch_a_linked_worktree_holds {
    use super::common::context::TestContext;
    use trunk_git::error::Code;
    use trunk_git::worktree::{BranchHold, Refusal, RemovalRisk, WorktreeRemoval};

    fn repo_with_branch(branch: &str) -> TestContext {
        let ctx = TestContext::builder()
            .with_file("README.md", "hello")
            .with_commit("Initial commit")
            .build();
        ctx.create_branch(branch, None).unwrap();
        ctx.checkout_branch("main").unwrap();
        ctx
    }

    fn removal(name: &str, path: &std::path::Path, go_ahead: bool) -> WorktreeRemoval {
        WorktreeRemoval {
            name: name.into(),
            path: path.display().to_string(),
            go_ahead,
        }
    }

    fn worktree_names(ctx: &TestContext) -> Vec<String> {
        ctx.repo()
            .worktrees()
            .unwrap()
            .iter()
            .filter_map(|name| name.ok().flatten().map(str::to_owned))
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    #[test]
    fn removes_a_clean_worktree_then_the_branch() {
        let ctx = repo_with_branch("wt-branch");
        let path = ctx.add_linked_worktree("wt", "wt-branch");

        let result = ctx.delete_branch_removing("wt-branch", &removal("wt", &path, false));

        assert_eq!(result.map(drop), Ok(()));
        ctx.assert_branch_not_exists("wt-branch");
        assert_eq!(worktree_names(&ctx), Vec::<String>::new());
        assert!(!path.exists());
    }

    #[test]
    fn offers_to_remove_a_clean_worktree() {
        let ctx = repo_with_branch("wt-branch");
        let path = ctx.add_linked_worktree("wt", "wt-branch");

        let hold = ctx.branch_hold("wt-branch").unwrap();

        assert_eq!(
            hold,
            BranchHold::Offer {
                name: "wt".into(),
                path: path.display().to_string(),
            }
        );
    }

    #[test]
    fn reports_an_unheld_branch() {
        let ctx = repo_with_branch("lonely");

        assert_eq!(ctx.branch_hold("lonely").unwrap(), BranchHold::NotHeld);
    }

    fn admin_dir(ctx: &TestContext, name: &str) -> std::path::PathBuf {
        ctx.repo().commondir().join("worktrees").join(name)
    }

    /// Generates, for one way a worktree may hold work: the preflight warns with
    /// `$reasons`, a delete without the go-ahead changes nothing, and a delete with it
    /// removes the worktree and the branch.
    macro_rules! warns_then_removes_on_the_go_ahead {
        ($case:ident, $arrange:expr, $reasons:expr) => {
            mod $case {
                use super::*;

                fn arranged() -> (TestContext, std::path::PathBuf) {
                    let ctx = repo_with_branch("wt-branch");
                    let path = ctx.add_linked_worktree("wt", "wt-branch");
                    let arrange: fn(&TestContext, &std::path::Path) = $arrange;
                    arrange(&ctx, &path);
                    (ctx, path)
                }

                #[test]
                fn warns_with_the_reasons() {
                    let (ctx, path) = arranged();

                    let hold = ctx.branch_hold("wt-branch").unwrap();

                    assert_eq!(
                        hold,
                        BranchHold::Warn {
                            name: "wt".into(),
                            path: path.display().to_string(),
                            reasons: $reasons,
                        }
                    );
                }

                #[test]
                fn refuses_without_the_go_ahead_and_changes_nothing() {
                    let (ctx, path) = arranged();
                    let before = snapshot(&ctx, &path);

                    let result =
                        ctx.delete_branch_removing("wt-branch", &removal("wt", &path, false));

                    assert_eq!(result.unwrap_err().code, Code::WorktreeAtRisk);
                    ctx.assert_branch_exists("wt-branch");
                    assert_eq!(snapshot(&ctx, &path), before);
                }

                #[test]
                fn removes_the_worktree_and_the_branch_on_the_go_ahead() {
                    let (ctx, path) = arranged();

                    let result =
                        ctx.delete_branch_removing("wt-branch", &removal("wt", &path, true));

                    assert_eq!(result.map(drop), Ok(()));
                    ctx.assert_branch_not_exists("wt-branch");
                    assert_eq!(worktree_names(&ctx), Vec::<String>::new());
                    assert!(!path.exists());
                }
            }
        };
    }

    /// Every path under the worktree and its admin entry, with each file's bytes.
    fn snapshot(ctx: &TestContext, path: &std::path::Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
        fn walk(dir: &std::path::Path, out: &mut Vec<(std::path::PathBuf, Vec<u8>)>) {
            let Ok(entries) = std::fs::read_dir(dir) else {
                out.push((dir.to_path_buf(), b"<unreadable>".to_vec()));
                return;
            };
            for entry in entries.flatten() {
                let entry_path = entry.path();
                if entry_path.is_dir() {
                    out.push((entry_path.clone(), Vec::new()));
                    walk(&entry_path, out);
                } else {
                    let bytes =
                        std::fs::read(&entry_path).unwrap_or_else(|_| b"<unreadable>".to_vec());
                    out.push((entry_path, bytes));
                }
            }
        }

        let mut out = Vec::new();
        walk(path, &mut out);
        walk(&admin_dir(ctx, "wt"), &mut out);
        out.sort();
        out
    }

    warns_then_removes_on_the_go_ahead!(
        when_a_tracked_file_is_modified,
        |_, path| std::fs::write(path.join("README.md"), "edited").unwrap(),
        vec![RemovalRisk::Changes]
    );

    warns_then_removes_on_the_go_ahead!(
        when_a_tracked_file_is_deleted,
        |_, path| std::fs::remove_file(path.join("README.md")).unwrap(),
        vec![RemovalRisk::Changes]
    );

    warns_then_removes_on_the_go_ahead!(
        when_an_untracked_file_is_present,
        |_, path| {
            std::fs::create_dir(path.join("notes")).unwrap();
            std::fs::write(path.join("notes/todo.txt"), "new").unwrap();
        },
        vec![RemovalRisk::Changes]
    );

    warns_then_removes_on_the_go_ahead!(
        when_the_index_cannot_be_read,
        |ctx, _| std::fs::write(admin_dir(ctx, "wt").join("index"), "not an index").unwrap(),
        vec![RemovalRisk::Unchecked]
    );

    warns_then_removes_on_the_go_ahead!(
        when_the_worktree_is_locked_with_a_reason,
        |ctx, _| std::fs::write(admin_dir(ctx, "wt").join("locked"), "on a usb stick\n").unwrap(),
        vec![RemovalRisk::Locked {
            reason: Some("on a usb stick".into())
        }]
    );

    warns_then_removes_on_the_go_ahead!(
        when_the_worktree_is_locked_without_a_reason,
        |ctx, _| std::fs::write(admin_dir(ctx, "wt").join("locked"), "").unwrap(),
        vec![RemovalRisk::Locked { reason: None }]
    );

    warns_then_removes_on_the_go_ahead!(
        when_the_lock_cannot_be_read,
        |ctx, _| {
            use std::os::unix::fs::PermissionsExt;

            let lock = admin_dir(ctx, "wt").join("locked");
            std::fs::write(&lock, "secret").unwrap();
            std::fs::set_permissions(&lock, std::fs::Permissions::from_mode(0o000)).unwrap();
        },
        vec![RemovalRisk::Locked { reason: None }]
    );

    warns_then_removes_on_the_go_ahead!(
        when_a_submodule_keeps_its_git_dir_in_the_admin_entry,
        |ctx, _| {
            let modules = admin_dir(ctx, "wt").join("modules/lib");
            std::fs::create_dir_all(&modules).unwrap();
            std::fs::write(modules.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        },
        vec![RemovalRisk::Submodules]
    );

    warns_then_removes_on_the_go_ahead!(
        when_a_locked_worktree_has_submodules_in_both_places,
        |ctx, path| {
            add_embedded_repository(path, "inner");
            std::fs::create_dir_all(admin_dir(ctx, "wt").join("modules/lib")).unwrap();
            std::fs::write(admin_dir(ctx, "wt").join("locked"), "").unwrap();
        },
        vec![
            RemovalRisk::Submodules,
            RemovalRisk::Locked { reason: None }
        ]
    );

    warns_then_removes_on_the_go_ahead!(
        when_an_embedded_repository_is_added_as_a_gitlink,
        |_, path| add_embedded_repository(path, "inner"),
        vec![RemovalRisk::Submodules]
    );

    /// A repository inside the worktree with a commit of its own, staged and committed
    /// in the worktree as a gitlink, which leaves the worktree's status clean.
    fn add_embedded_repository(worktree: &std::path::Path, name: &str) {
        let inner = git2::Repository::init(worktree.join(name)).unwrap();
        std::fs::write(worktree.join(name).join("only-here.txt"), "precious").unwrap();
        commit_all(&inner, "inner commit");

        let outer = git2::Repository::open(worktree).unwrap();
        let mut index = outer.index().unwrap();
        index.add_path(std::path::Path::new(name)).unwrap();
        index.write().unwrap();
        commit_all(&outer, "add inner");
    }

    fn commit_all(repo: &git2::Repository, message: &str) {
        let mut index = repo.index().unwrap();
        index
            .add_all(["*"], git2::IndexAddOption::DEFAULT, None)
            .unwrap();
        index.write().unwrap();
        let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
        let signature = git2::Signature::now("Test User", "test@example.com").unwrap();
        let parent = repo.head().ok().and_then(|head| head.peel_to_commit().ok());
        let parents: Vec<&git2::Commit<'_>> = parent.iter().collect();
        repo.commit(
            Some("HEAD"),
            &signature,
            &signature,
            message,
            &tree,
            &parents,
        )
        .unwrap();
    }

    mod when_a_changed_tracked_file_cannot_be_read {
        use super::*;
        use std::os::unix::fs::PermissionsExt;

        /// Same size as the committed file, so status must read it to tell, and the read
        /// fails while the index still loads.
        #[test]
        fn warns_that_its_changes_could_not_be_checked() {
            let ctx = repo_with_branch("wt-branch");
            let path = ctx.add_linked_worktree("wt", "wt-branch");
            let readme = path.join("README.md");
            std::fs::write(&readme, "HELLO").unwrap();
            std::fs::set_permissions(&readme, std::fs::Permissions::from_mode(0o000)).unwrap();

            let hold = ctx.branch_hold("wt-branch").unwrap();

            assert_eq!(
                hold,
                BranchHold::Warn {
                    name: "wt".into(),
                    path: path.display().to_string(),
                    reasons: vec![RemovalRisk::Unchecked],
                }
            );
        }
    }

    mod when_an_unpopulated_gitlink_is_in_the_index {
        use super::*;

        #[test]
        fn offers_without_a_warning() {
            let ctx = repo_with_branch("wt-branch");
            let path = ctx.add_linked_worktree("wt", "wt-branch");
            add_embedded_repository(&path, "inner");
            std::fs::remove_dir_all(path.join("inner")).unwrap();
            std::fs::create_dir(path.join("inner")).unwrap();

            let hold = ctx.branch_hold("wt-branch").unwrap();

            assert_eq!(
                hold,
                BranchHold::Offer {
                    name: "wt".into(),
                    path: path.display().to_string(),
                }
            );
        }
    }

    mod when_a_directory_cannot_be_read {
        use super::*;
        use std::os::unix::fs::PermissionsExt;

        /// Restores search permission so the temporary directory can be cleaned up.
        struct Unreadable(std::path::PathBuf);

        impl Drop for Unreadable {
            fn drop(&mut self) {
                let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
            }
        }

        fn with_unreadable_directory(path: &std::path::Path) -> Unreadable {
            let secret = path.join("secret");
            std::fs::create_dir(&secret).unwrap();
            std::fs::write(secret.join("key.txt"), "hidden").unwrap();
            std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o000)).unwrap();
            Unreadable(secret)
        }

        #[test]
        fn going_ahead_from_the_warning_unregisters_the_worktree_names_what_is_left_and_keeps_the_branch()
         {
            let ctx = repo_with_branch("wt-branch");
            let path = ctx.add_linked_worktree("wt", "wt-branch");
            std::fs::write(path.join("README.md"), "edited").unwrap();
            std::fs::write(path.join("zzz.txt"), "after the secret").unwrap();
            let _guard = with_unreadable_directory(&path);

            let error = ctx
                .delete_branch_removing("wt-branch", &removal("wt", &path, true))
                .unwrap_err();

            assert_eq!(error.code, Code::WorktreePartlyRemoved);
            assert!(
                error
                    .message
                    .contains(&path.join("secret").display().to_string())
            );
            ctx.assert_branch_exists("wt-branch");
            assert_eq!(worktree_names(&ctx), Vec::<String>::new());
            assert!(!path.join("README.md").exists());
            assert!(!path.join("zzz.txt").exists());
            assert!(!path.join(".git").exists());
        }

        #[test]
        fn accepting_the_offer_ends_in_the_same_partial_removal() {
            let ctx = repo_with_branch("wt-branch");
            let path = ctx.add_linked_worktree("wt", "wt-branch");
            let _guard = with_unreadable_directory(&path);

            let error = ctx
                .delete_branch_removing("wt-branch", &removal("wt", &path, false))
                .unwrap_err();

            assert_eq!(error.code, Code::WorktreePartlyRemoved);
            ctx.assert_branch_exists("wt-branch");
        }
    }

    fn set_admin_head(ctx: &TestContext, name: &str, branch: &str) {
        std::fs::write(
            admin_dir(ctx, name).join("HEAD"),
            format!("ref: refs/heads/{branch}\n"),
        )
        .unwrap();
    }

    fn assert_refused_and_unchanged(
        ctx: &TestContext,
        path: &std::path::Path,
        expected: BranchHold,
    ) {
        let before = snapshot(ctx, path);

        let hold = ctx.branch_hold("wt-branch").unwrap();
        let plain = ctx.delete_branch("wt-branch");
        let removing = ctx.delete_branch_removing("wt-branch", &removal("wt", path, true));

        assert_eq!(hold, expected);
        assert_eq!(plain.unwrap_err().code, Code::WorktreeChanged);
        assert_eq!(removing.unwrap_err().code, Code::WorktreeRefused);
        ctx.assert_branch_exists("wt-branch");
        assert_eq!(snapshot(ctx, path), before);
    }

    fn git_in(dir: &std::path::Path, args: &[&str]) -> std::process::Output {
        std::process::Command::new("git")
            .args(args)
            .current_dir(dir)
            .env("GIT_SEQUENCE_EDITOR", "sed -i.bak s/^pick/edit/")
            .env("GIT_EDITOR", "true")
            .env("LC_ALL", "C")
            .output()
            .unwrap()
    }

    /// Commit two edits of README.md in the worktree at `path`, then run
    /// `git rebase <args>` there, which must stop: at an `edit` step, or on a conflict.
    fn stop_mid_rebase(path: &std::path::Path, args: &[&str]) {
        for content in ["first edit", "second edit"] {
            std::fs::write(path.join("README.md"), content).unwrap();
            let committed = git_in(path, &["commit", "-qam", content]);
            assert!(committed.status.success(), "{committed:?}");
        }

        git_in(path, &[&["rebase"], args].concat());
        let status = git_in(path, &["status"]).stdout;

        assert!(
            String::from_utf8_lossy(&status).contains("rebase in progress"),
            "the rebase did not stop"
        );
    }

    /// The worktree path `git branch -D` names when it refuses to delete `branch`.
    fn path_git_names(ctx: &TestContext, branch: &str) -> String {
        let output = git_in(ctx.repo_path(), &["branch", "-D", branch]);
        let stderr = String::from_utf8(output.stderr).unwrap();

        assert!(!output.status.success(), "git deleted {branch}");
        stderr
            .split("used by worktree at '")
            .nth(1)
            .and_then(|rest| rest.split('\'').next())
            .unwrap_or_else(|| panic!("git refused otherwise: {stderr}"))
            .to_owned()
    }

    mod refuses_and_changes_nothing {
        use super::*;

        #[test]
        fn and_the_rebase_it_refused_for_still_finishes() {
            let ctx = repo_with_branch("wt-branch");
            let path = ctx.add_linked_worktree("wt", "wt-branch");
            stop_mid_rebase(&path, &["-i", "HEAD~1"]);
            let _ = ctx.delete_branch("wt-branch");

            let finished = git_in(&path, &["rebase", "--continue"]);

            assert!(finished.status.success(), "{finished:?}");
            ctx.assert_branch_exists("wt-branch");
        }

        #[test]
        fn when_the_worktree_is_rebasing_the_branch_with_the_apply_backend() {
            let ctx = repo_with_branch("wt-branch");
            let path = ctx.add_linked_worktree("wt", "wt-branch");
            stop_mid_rebase(&path, &["--apply", "--onto", "HEAD~2", "HEAD~1"]);
            let named = path_git_names(&ctx, "wt-branch");

            assert_refused_and_unchanged(
                &ctx,
                &path,
                BranchHold::Refuse {
                    paths: vec![named],
                    reason: Refusal::Rebasing,
                },
            );
        }

        #[test]
        fn when_the_worktree_directory_was_moved_away() {
            let ctx = repo_with_branch("wt-branch");
            let path = ctx.add_linked_worktree("wt", "wt-branch");
            std::fs::rename(&path, ctx.worktrees_dir().join("elsewhere")).unwrap();
            let named = path_git_names(&ctx, "wt-branch");

            assert_refused_and_unchanged(
                &ctx,
                &path,
                BranchHold::Refuse {
                    paths: vec![named],
                    reason: Refusal::Missing,
                },
            );
        }

        #[test]
        fn when_the_worktree_is_locked_and_its_directory_is_absent() {
            let ctx = repo_with_branch("wt-branch");
            let path = ctx.add_linked_worktree("wt", "wt-branch");
            let locked = git_in(
                ctx.repo_path(),
                &["worktree", "lock", "--reason", "usb", "wt"],
            );
            assert!(locked.status.success(), "{locked:?}");
            std::fs::rename(&path, ctx.worktrees_dir().join("unmounted")).unwrap();
            let named = path_git_names(&ctx, "wt-branch");

            assert_refused_and_unchanged(
                &ctx,
                &path,
                BranchHold::Refuse {
                    paths: vec![named],
                    reason: Refusal::Missing,
                },
            );
        }

        #[test]
        fn when_a_worktree_recorded_by_relative_path_was_moved_away() {
            let ctx = repo_with_branch("wt-branch");
            let path = ctx.worktrees_dir().join("wt");
            let added = git_in(
                ctx.repo_path(),
                &[
                    "worktree",
                    "add",
                    "-q",
                    "--relative-paths",
                    &path.display().to_string(),
                    "wt-branch",
                ],
            );
            assert!(added.status.success(), "{added:?}");
            std::fs::rename(&path, ctx.worktrees_dir().join("elsewhere")).unwrap();
            let named = path_git_names(&ctx, "wt-branch");

            assert_refused_and_unchanged(
                &ctx,
                &path,
                BranchHold::Refuse {
                    paths: vec![named],
                    reason: Refusal::Missing,
                },
            );
        }

        #[test]
        fn when_two_worktrees_hold_the_branch_and_one_is_missing() {
            let ctx = repo_with_branch("wt-branch");
            ctx.create_branch("other", None).unwrap();
            ctx.checkout_branch("main").unwrap();
            let path = ctx.add_linked_worktree("wt", "wt-branch");
            let second = ctx.add_linked_worktree("wt2", "other");
            set_admin_head(&ctx, "wt2", "wt-branch");
            std::fs::rename(&second, ctx.worktrees_dir().join("elsewhere")).unwrap();

            assert_refused_and_unchanged(
                &ctx,
                &path,
                BranchHold::Refuse {
                    paths: vec![path.display().to_string(), second.display().to_string()],
                    reason: Refusal::SeveralHolders,
                },
            );
        }

        #[test]
        fn when_a_worktree_rebase_will_move_the_branches_through_update_refs() {
            let ctx = repo_with_branch("wt-branch");
            let path = ctx.add_linked_worktree("wt", "wt-branch");
            for side in ["side", "later-side"] {
                std::fs::write(path.join("README.md"), side).unwrap();
                assert!(git_in(&path, &["commit", "-qam", side]).status.success());
                assert!(git_in(&path, &["branch", side]).status.success());
            }
            stop_mid_rebase(&path, &["-i", "--update-refs", "HEAD~4"]);

            for side in ["side", "later-side"] {
                let named = path_git_names(&ctx, side);

                let hold = ctx.branch_hold(side).unwrap();
                let result = ctx.delete_branch(side);

                assert_eq!(
                    hold,
                    BranchHold::Refuse {
                        paths: vec![named],
                        reason: Refusal::Rebasing,
                    },
                    "{side}"
                );
                assert_eq!(result.unwrap_err().code, Code::WorktreeChanged);
                ctx.assert_branch_exists(side);
            }
        }

        #[test]
        fn when_the_worktree_is_rebasing_the_branch_interactively() {
            let ctx = repo_with_branch("wt-branch");
            let path = ctx.add_linked_worktree("wt", "wt-branch");
            stop_mid_rebase(&path, &["-i", "HEAD~1"]);
            let named = path_git_names(&ctx, "wt-branch");

            assert_refused_and_unchanged(
                &ctx,
                &path,
                BranchHold::Refuse {
                    paths: vec![named],
                    reason: Refusal::Rebasing,
                },
            );
        }

        #[test]
        fn when_the_worktree_does_not_point_back_at_its_admin_entry() {
            let ctx = repo_with_branch("wt-branch");
            ctx.create_branch("other", None).unwrap();
            ctx.checkout_branch("main").unwrap();
            let path = ctx.add_linked_worktree("wt", "wt-branch");
            let other = ctx.add_linked_worktree("wt2", "other");
            std::fs::copy(other.join(".git"), path.join(".git")).unwrap();

            assert_refused_and_unchanged(
                &ctx,
                &path,
                BranchHold::Refuse {
                    paths: vec![path.display().to_string()],
                    reason: Refusal::Mismatched,
                },
            );
        }

        #[test]
        fn when_the_admin_entry_records_something_other_than_a_git_file() {
            let ctx = repo_with_branch("wt-branch");
            let path = ctx.add_linked_worktree("wt", "wt-branch");
            std::fs::write(
                admin_dir(&ctx, "wt").join("gitdir"),
                format!("{}\n", path.join("README.md").display()),
            )
            .unwrap();

            assert_refused_and_unchanged(
                &ctx,
                &path,
                BranchHold::Refuse {
                    paths: vec![path.display().to_string()],
                    reason: Refusal::Mismatched,
                },
            );
        }

        #[test]
        fn when_the_recorded_file_is_not_named_git_though_it_points_back() {
            let ctx = repo_with_branch("wt-branch");
            let path = ctx.add_linked_worktree("wt", "wt-branch");
            std::fs::copy(path.join(".git"), path.join("notgit")).unwrap();
            std::fs::write(
                admin_dir(&ctx, "wt").join("gitdir"),
                format!("{}\n", path.join("notgit").display()),
            )
            .unwrap();

            assert_refused_and_unchanged(
                &ctx,
                &path,
                BranchHold::Refuse {
                    paths: vec![path.display().to_string()],
                    reason: Refusal::Mismatched,
                },
            );
        }

        #[test]
        fn when_two_linked_worktrees_hold_the_branch() {
            let ctx = repo_with_branch("wt-branch");
            ctx.create_branch("other", None).unwrap();
            ctx.checkout_branch("main").unwrap();
            let path = ctx.add_linked_worktree("wt", "wt-branch");
            let second = ctx.add_linked_worktree("wt2", "other");
            set_admin_head(&ctx, "wt2", "wt-branch");

            assert_refused_and_unchanged(
                &ctx,
                &path,
                BranchHold::Refuse {
                    paths: vec![path.display().to_string(), second.display().to_string()],
                    reason: Refusal::SeveralHolders,
                },
            );
        }

        #[test]
        fn when_the_worktree_is_open_in_a_tab() {
            let mut ctx = repo_with_branch("wt-branch");
            let path = ctx.add_linked_worktree("wt", "wt-branch");
            ctx.open_in_tab(&path);

            assert_refused_and_unchanged(
                &ctx,
                &path,
                BranchHold::Refuse {
                    paths: vec![path.display().to_string()],
                    reason: Refusal::OpenInTab,
                },
            );
        }

        #[test]
        fn when_the_tab_opened_the_worktree_through_a_symlink() {
            let mut ctx = repo_with_branch("wt-branch");
            let path = ctx.add_linked_worktree("wt", "wt-branch");
            let alias = ctx.worktrees_dir().join("alias");
            std::os::unix::fs::symlink(&path, &alias).unwrap();
            ctx.open_in_tab(&alias);

            assert_refused_and_unchanged(
                &ctx,
                &path,
                BranchHold::Refuse {
                    paths: vec![path.display().to_string()],
                    reason: Refusal::OpenInTab,
                },
            );
        }

        #[test]
        fn when_a_repository_inside_the_worktree_is_open_in_a_tab() {
            let mut ctx = repo_with_branch("wt-branch");
            let path = ctx.add_linked_worktree("wt", "wt-branch");
            git2::Repository::init(path.join("inner")).unwrap();
            ctx.open_in_tab(&path.join("inner"));

            let hold = ctx.branch_hold("wt-branch").unwrap();

            assert_eq!(
                hold,
                BranchHold::Refuse {
                    paths: vec![path.display().to_string()],
                    reason: Refusal::OpenInTab,
                }
            );
        }
    }

    fn main_root(ctx: &TestContext) -> String {
        ctx.repo_path()
            .canonicalize()
            .unwrap()
            .display()
            .to_string()
    }

    /// Commit an edit in the worktree at `path`, then start a bisect there and leave HEAD
    /// detached, as a bisect does once it checks out a commit to test.
    fn start_bisect(path: &std::path::Path) {
        std::fs::write(path.join("README.md"), "bisected").unwrap();
        let committed = git_in(path, &["commit", "-qam", "bisected"]);
        let started = git_in(path, &["bisect", "start", "HEAD", "HEAD~1"]);
        let detached = git_in(path, &["switch", "-q", "--detach"]);

        for step in [committed, started, detached] {
            assert!(step.status.success(), "{step:?}");
        }
    }

    #[test]
    fn leaves_the_worktree_when_the_main_worktree_holds_the_branch_too() {
        let ctx = repo_with_branch("wt-branch");
        let path = ctx.add_linked_worktree("wt", "wt-branch");
        set_admin_head(&ctx, "wt", "main");

        let mut both = vec![main_root(&ctx), path.display().to_string()];
        both.sort();

        let hold = ctx.branch_hold("main").unwrap();
        let result = ctx.delete_branch_removing("main", &removal("wt", &path, true));

        assert_eq!(
            hold,
            BranchHold::Refuse {
                paths: both,
                reason: Refusal::SeveralHolders,
            }
        );
        assert_eq!(result.unwrap_err().code, Code::CannotDeleteHead);
        assert_eq!(worktree_names(&ctx), ["wt"]);
    }

    #[test]
    fn refuses_from_a_linked_tab_a_branch_the_main_worktree_has_checked_out() {
        let mut ctx = repo_with_branch("wt-branch");
        let path = ctx.add_linked_worktree("wt", "wt-branch");

        let hold = ctx.branch_hold_in(&path, "main").unwrap();
        let result = ctx.delete_branch_in(&path, "main");

        assert_eq!(
            hold,
            BranchHold::Refuse {
                paths: vec![main_root(&ctx)],
                reason: Refusal::CheckedOut,
            }
        );
        assert_eq!(result.unwrap_err().code, Code::WorktreeChanged);
        ctx.assert_branch_exists("main");
    }

    #[test]
    fn refuses_from_a_linked_tab_a_branch_the_main_worktree_is_rebasing() {
        let mut ctx = repo_with_branch("wt-branch");
        let path = ctx.add_linked_worktree("wt", "wt-branch");
        stop_mid_rebase(ctx.repo_path(), &["-i", "HEAD~1"]);

        let hold = ctx.branch_hold_in(&path, "main").unwrap();
        let result = ctx.delete_branch_in(&path, "main");

        assert_eq!(
            hold,
            BranchHold::Refuse {
                paths: vec![main_root(&ctx)],
                reason: Refusal::Rebasing,
            }
        );
        assert_eq!(result.unwrap_err().code, Code::WorktreeChanged);
        ctx.assert_branch_exists("main");
    }

    #[test]
    fn removes_nothing_from_a_linked_tab_when_the_main_worktree_holds_the_branch_too() {
        let ctx = repo_with_branch("wt-branch");
        ctx.create_branch("other", None).unwrap();
        ctx.checkout_branch("main").unwrap();
        let path = ctx.add_linked_worktree("wt", "wt-branch");
        let third = ctx.add_linked_worktree("wt3", "other");
        set_admin_head(&ctx, "wt", "main");
        let from_third = git2::Repository::open(&third).unwrap();

        let result = trunk_git::worktree::remove(
            &from_third,
            &"main".parse().unwrap(),
            &removal("wt", &path, true),
            &[],
        );

        assert_eq!(result.unwrap_err().code, Code::WorktreeRefused);
        assert!(path.join("README.md").exists());
    }

    #[test]
    fn refuses_a_branch_a_linked_worktree_is_bisecting() {
        let ctx = repo_with_branch("wt-branch");
        let path = ctx.add_linked_worktree("wt", "wt-branch");
        start_bisect(&path);

        let hold = ctx.branch_hold("wt-branch").unwrap();
        let result = ctx.delete_branch("wt-branch");

        assert_eq!(
            hold,
            BranchHold::Refuse {
                paths: vec![path.display().to_string()],
                reason: Refusal::Bisecting,
            }
        );
        assert_eq!(result.unwrap_err().code, Code::WorktreeChanged);
        ctx.assert_branch_exists("wt-branch");
    }

    mod when_the_tabs_own_worktree_uses_the_branch {
        use super::*;

        #[test]
        fn refuses_a_branch_it_is_rebasing_and_the_rebase_still_finishes() {
            let ctx = repo_with_branch("wt-branch");
            ctx.checkout_branch("wt-branch").unwrap();
            stop_mid_rebase(ctx.repo_path(), &["-i", "HEAD~1"]);

            let hold = ctx.branch_hold("wt-branch").unwrap();
            let result = ctx.delete_branch("wt-branch");
            let finished = git_in(ctx.repo_path(), &["rebase", "--continue"]);

            assert_eq!(
                hold,
                BranchHold::Refuse {
                    paths: vec![main_root(&ctx)],
                    reason: Refusal::Rebasing,
                }
            );
            assert_eq!(result.unwrap_err().code, Code::WorktreeChanged);
            assert!(finished.status.success(), "{finished:?}");
            ctx.assert_branch_exists("wt-branch");
        }

        #[test]
        fn refuses_a_branch_it_is_bisecting() {
            let ctx = repo_with_branch("wt-branch");
            ctx.checkout_branch("wt-branch").unwrap();
            start_bisect(ctx.repo_path());

            let hold = ctx.branch_hold("wt-branch").unwrap();
            let result = ctx.delete_branch("wt-branch");

            assert_eq!(
                hold,
                BranchHold::Refuse {
                    paths: vec![main_root(&ctx)],
                    reason: Refusal::Bisecting,
                }
            );
            assert_eq!(result.unwrap_err().code, Code::WorktreeChanged);
            ctx.assert_branch_exists("wt-branch");
        }
    }

    #[test]
    fn does_not_take_a_branch_whose_name_is_not_utf8_for_its_lossy_spelling() {
        let ctx = repo_with_branch("wt-branch");
        let path = ctx.add_linked_worktree("wt", "wt-branch");
        std::fs::write(
            admin_dir(&ctx, "wt").join("HEAD"),
            b"ref: refs/heads/caf\xE9\n",
        )
        .unwrap();
        ctx.create_branch("caf\u{FFFD}", None).unwrap();
        ctx.checkout_branch("main").unwrap();

        let hold = ctx.branch_hold("caf\u{FFFD}").unwrap();

        assert_eq!(hold, BranchHold::NotHeld);
        assert!(path.join("README.md").exists());
    }

    #[test]
    fn leaves_nothing_at_the_path_when_the_recorded_path_is_a_symlink_to_it() {
        let ctx = repo_with_branch("wt-branch");
        let path = ctx.add_linked_worktree("wt", "wt-branch");
        let alias = ctx.worktrees_dir().join("alias");
        std::os::unix::fs::symlink(&path, &alias).unwrap();
        std::fs::write(
            admin_dir(&ctx, "wt").join("gitdir"),
            format!("{}\n", alias.join(".git").display()),
        )
        .unwrap();

        let result = ctx.delete_branch_removing("wt-branch", &removal("wt", &path, false));

        assert_eq!(result.map(drop), Ok(()));
        ctx.assert_branch_not_exists("wt-branch");
        assert!(!path.exists());
    }

    #[test]
    fn removes_nothing_when_another_worktree_took_the_branch_after_the_offer() {
        let ctx = repo_with_branch("wt-branch");
        let path = ctx.add_linked_worktree("wt", "wt-branch");
        let offered = removal("wt", &path, false);
        set_admin_head(&ctx, "wt", "main");
        ctx.add_linked_worktree("wt2", "wt-branch");

        let result = ctx.delete_branch_removing("wt-branch", &offered);

        assert_eq!(result.unwrap_err().code, Code::WorktreeChanged);
        assert_eq!(worktree_names(&ctx), ["wt", "wt2"]);
        assert!(path.join("README.md").exists());
    }

    #[test]
    fn removes_nothing_when_the_branch_is_already_gone() {
        let ctx = repo_with_branch("wt-branch");
        let path = ctx.add_linked_worktree("wt", "wt-branch");
        ctx.repo()
            .find_reference("refs/heads/wt-branch")
            .unwrap()
            .delete()
            .unwrap();

        let result = ctx.delete_branch_removing("wt-branch", &removal("wt", &path, true));

        assert_eq!(result.unwrap_err().code, Code::GitNotFound);
        assert_eq!(worktree_names(&ctx), ["wt"]);
    }

    #[test]
    fn says_the_worktree_went_when_the_branch_will_not_delete() {
        let ctx = repo_with_branch("wt-branch");
        let path = ctx.add_linked_worktree("wt", "wt-branch");
        std::fs::write(ctx.repo().path().join("refs/heads/wt-branch.lock"), "").unwrap();

        let error = ctx
            .delete_branch_removing("wt-branch", &removal("wt", &path, false))
            .unwrap_err();

        assert_eq!(error.code, Code::BranchNotDeleted);
        assert!(!path.exists());
        ctx.assert_branch_exists("wt-branch");
    }

    #[test]
    fn deletes_nothing_unasked_when_a_worktree_took_the_branch_after_the_question() {
        let ctx = repo_with_branch("wt-branch");
        ctx.create_branch("other", None).unwrap();
        ctx.checkout_branch("main").unwrap();
        let path = ctx.add_linked_worktree("wt", "wt-branch");
        let other = ctx.add_linked_worktree("wt2", "other");
        std::fs::copy(other.join(".git"), path.join(".git")).unwrap();

        let result = ctx.delete_branch("wt-branch");

        assert_eq!(result.unwrap_err().code, Code::WorktreeChanged);
        ctx.assert_branch_exists("wt-branch");
    }

    mod offers_without_a_warning {
        use super::*;

        fn assert_offered(ctx: &TestContext, path: &std::path::Path) {
            assert_eq!(
                ctx.branch_hold("wt-branch").unwrap(),
                BranchHold::Offer {
                    name: "wt".into(),
                    path: path.display().to_string(),
                }
            );
        }

        #[test]
        fn when_the_gitfiles_are_relative() {
            let ctx = repo_with_branch("wt-branch");
            let path = ctx.add_linked_worktree("wt", "wt-branch");
            let admin = admin_dir(&ctx, "wt").canonicalize().unwrap();
            std::fs::write(
                admin.join("gitdir"),
                format!("{}\n", relative(&admin, &path.join(".git")).display()),
            )
            .unwrap();
            std::fs::write(
                path.join(".git"),
                format!("gitdir: {}\n", relative(&path, &admin).display()),
            )
            .unwrap();

            assert_offered(&ctx, &path);
            ctx.delete_branch_removing("wt-branch", &removal("wt", &path, false))
                .unwrap();
            assert!(!path.exists());
        }

        #[test]
        fn when_a_clean_worktree_is_sparse() {
            let ctx = TestContext::builder()
                .with_file("README.md", "hello")
                .with_file("out/left.txt", "outside the cone")
                .with_commit("Initial commit")
                .build();
            ctx.create_branch("wt-branch", None).unwrap();
            ctx.checkout_branch("main").unwrap();
            let path = ctx.add_linked_worktree("wt", "wt-branch");
            let git = |args: &[&str]| {
                std::process::Command::new("git")
                    .args(args)
                    .current_dir(&path)
                    .output()
                    .unwrap()
            };
            let sparse = git(&["sparse-checkout", "set", "keep"]);
            assert!(sparse.status.success(), "{sparse:?}");
            let listed = String::from_utf8(git(&["ls-files", "-t"]).stdout).unwrap();
            assert!(listed.contains("S out/left.txt"), "{listed}");

            assert_offered(&ctx, &path);
        }
    }

    /// `to` relative to directory `from`, both absolute and canonical.
    fn relative(from: &std::path::Path, to: &std::path::Path) -> std::path::PathBuf {
        let from: Vec<_> = from.components().collect();
        let to: Vec<_> = to.components().collect();
        let shared = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
        let mut path = std::path::PathBuf::new();
        for _ in shared..from.len() {
            path.push("..");
        }
        for component in &to[shared..] {
            path.push(component);
        }
        path
    }
}

mod checking_out_a_remote_branch {
    use super::*;

    /// `repo_where_feat_changes_a_and_b`, with `remote` holding branch `topic` at
    /// `feat`'s commit and no local `topic`.
    pub fn repo_with_remote_topic(remote: &str) -> TestContext {
        let ctx = repo_where_feat_changes_a_and_b();
        let repo = ctx.repo();
        repo.remote(remote, "file:///nowhere").unwrap();
        let feat = repo.revparse_single("feat").unwrap().id();
        repo.reference(
            &format!("refs/remotes/{remote}/topic"),
            feat,
            false,
            "fetch",
        )
        .unwrap();
        drop(repo);
        ctx
    }

    pub fn tip(ctx: &TestContext, refname: &str) -> git2::Oid {
        ctx.repo().revparse_single(refname).unwrap().id()
    }

    fn upstream(ctx: &TestContext, branch: &str) -> Option<String> {
        let repo = ctx.repo();
        let branch = repo.find_branch(branch, git2::BranchType::Local).unwrap();
        branch
            .upstream()
            .ok()
            .and_then(|upstream| upstream.name().ok().flatten().map(str::to_owned))
    }

    fn local_branches(ctx: &TestContext) -> Vec<String> {
        let mut names: Vec<String> = ctx
            .list_refs()
            .unwrap()
            .local
            .into_iter()
            .map(|branch| branch.name)
            .collect();
        names.sort();
        names
    }

    #[test]
    fn creates_a_local_branch_tracking_it_and_keeps_an_unrelated_edit() {
        let ctx = repo_with_remote_topic("origin");
        std::fs::write(ctx.repo_path().join("c"), "edit").unwrap();

        ctx.checkout_remote_branch("refs/remotes/origin/topic")
            .unwrap();

        ctx.assert_head_at("topic");
        assert_eq!(tip(&ctx, "topic"), tip(&ctx, "feat"));
        assert_eq!(upstream(&ctx, "topic").as_deref(), Some("origin/topic"));
        ctx.assert_file_content("a", "feat");
        ctx.assert_file_content("c", "edit");
    }

    #[test]
    fn tracks_the_remote_branch_past_a_local_branch_and_a_tag_of_its_short_name() {
        let ctx = repo_with_remote_topic("origin");
        {
            let repo = ctx.repo();
            let main = repo.head().unwrap().peel_to_commit().unwrap();
            repo.branch("origin/topic", &main, false).unwrap();
            repo.tag_lightweight("origin/topic", main.as_object(), false)
                .unwrap();
        }

        ctx.checkout_remote_branch("refs/remotes/origin/topic")
            .unwrap();

        assert_eq!(tip(&ctx, "refs/heads/topic"), tip(&ctx, "refs/heads/feat"));
        assert_eq!(upstream(&ctx, "topic").as_deref(), Some("origin/topic"));
    }

    #[test]
    fn names_the_local_branch_after_the_remote_prefix_when_the_remote_name_holds_a_slash() {
        let ctx = repo_with_remote_topic("my/fork");

        let name = ctx
            .checkout_remote_branch("refs/remotes/my/fork/topic")
            .unwrap();

        assert_eq!(name.as_str(), "topic");
        ctx.assert_head_at("topic");
        assert_eq!(upstream(&ctx, "topic").as_deref(), Some("my/fork/topic"));
    }

    /// `repo_where_feat_changes_a_and_b`, with remote `remote` fetching through
    /// `fetch` and its tracking ref `tracking` at `feat`'s commit.
    pub fn repo_with_remote_fetching(remote: &str, fetch: &str, tracking: &str) -> TestContext {
        let ctx = repo_where_feat_changes_a_and_b();
        let repo = ctx.repo();
        repo.remote_with_fetch(remote, "file:///nowhere", fetch)
            .unwrap();
        let feat = repo.revparse_single("feat").unwrap().id();
        repo.reference(tracking, feat, false, "fetch").unwrap();
        drop(repo);
        ctx
    }

    fn merge_config(ctx: &TestContext, branch: &str) -> String {
        ctx.repo()
            .config()
            .unwrap()
            .snapshot()
            .unwrap()
            .get_str(&format!("branch.{branch}.merge"))
            .unwrap()
            .to_owned()
    }

    /// git maps the tracking ref back through the fetch refspec, so the upstream names
    /// the branch on the remote, not one guessed from the local name.
    #[test]
    fn tracks_the_remote_branch_a_renaming_refspec_fetched() {
        let ctx = repo_with_remote_fetching(
            "origin",
            "+refs/heads/team/*:refs/remotes/origin/*",
            "refs/remotes/origin/topic",
        );

        let name = ctx
            .checkout_remote_branch("refs/remotes/origin/topic")
            .unwrap();

        assert_eq!(name.as_str(), "topic");
        assert_eq!(merge_config(&ctx, "topic"), "refs/heads/team/topic");
        assert_eq!(upstream(&ctx, "topic").as_deref(), Some("origin/topic"));
    }

    #[test]
    fn names_the_branch_from_a_tracking_namespace_the_remote_is_not_named_after() {
        let ctx = repo_with_remote_fetching(
            "up",
            "+refs/heads/*:refs/remotes/upstream/*",
            "refs/remotes/upstream/topic",
        );

        let name = ctx
            .checkout_remote_branch("refs/remotes/upstream/topic")
            .unwrap();

        assert_eq!(name.as_str(), "topic");
        ctx.assert_head_at("topic");
        assert_eq!(merge_config(&ctx, "topic"), "refs/heads/topic");
        assert_eq!(upstream(&ctx, "topic").as_deref(), Some("upstream/topic"));
    }

    #[test]
    fn tracks_the_remote_branch_of_a_fetch_destination_written_without_refs() {
        let ctx = repo_with_remote_fetching(
            "short",
            "+refs/heads/*:remotes/short/*",
            "refs/remotes/short/topic",
        );

        let name = ctx
            .checkout_remote_branch("refs/remotes/short/topic")
            .unwrap();

        assert_eq!(name.as_str(), "topic");
        ctx.assert_head_at("topic");
        assert_eq!(merge_config(&ctx, "topic"), "refs/heads/topic");
        assert_eq!(upstream(&ctx, "topic").as_deref(), Some("short/topic"));
    }

    #[test]
    fn refuses_an_edit_the_remote_branch_would_overwrite_and_creates_nothing() {
        let ctx = repo_with_remote_topic("origin");
        std::fs::write(ctx.repo_path().join("a"), "edit").unwrap();

        let err = ctx
            .checkout_remote_branch("refs/remotes/origin/topic")
            .unwrap_err();

        assert_eq!(err.code, Code::DirtyWorkdir);
        ctx.assert_branch_not_exists("topic");
        ctx.assert_head_at("main");
        ctx.assert_file_content("a", "edit");
        let config = ctx.repo().config().unwrap().snapshot().unwrap();
        assert_eq!(
            config.get_str("branch.topic.remote").unwrap_err().code(),
            git2::ErrorCode::NotFound
        );
        assert_eq!(
            config.get_str("branch.topic.merge").unwrap_err().code(),
            git2::ErrorCode::NotFound
        );
    }

    #[test]
    fn refuses_a_short_name_and_creates_nothing() {
        let ctx = repo_with_remote_topic("origin");

        let err = ctx.checkout_remote_branch("origin/topic").unwrap_err();

        assert_eq!(err.code, Code::NotARemoteBranch);
        ctx.assert_branch_not_exists("topic");
        ctx.assert_head_at("main");
    }

    mod when_a_local_branch_has_its_name {
        use super::*;

        fn repo_with_local_topic_at(start: &str) -> TestContext {
            let ctx = repo_with_remote_topic("origin");
            {
                let repo = ctx.repo();
                let commit = repo
                    .revparse_single(start)
                    .unwrap()
                    .peel_to_commit()
                    .unwrap();
                repo.branch("topic", &commit, false).unwrap();
            }
            ctx
        }

        #[test]
        fn checks_out_the_local_branch_where_it_is() {
            let ctx = repo_with_local_topic_at("main");
            let main = tip(&ctx, "main");
            let before = local_branches(&ctx);

            ctx.checkout_remote_branch("refs/remotes/origin/topic")
                .unwrap();

            ctx.assert_head_at("topic");
            assert_eq!(tip(&ctx, "topic"), main);
            assert_eq!(local_branches(&ctx), before);
        }

        #[test]
        fn refuses_a_local_branch_a_linked_worktree_holds_before_touching_files() {
            let ctx = repo_with_local_topic_at("feat");
            ctx.add_linked_worktree("wt", "topic");

            let err = ctx
                .checkout_remote_branch("refs/remotes/origin/topic")
                .unwrap_err();

            assert_eq!(err.code, Code::BranchInWorktree);
            ctx.assert_head_at("main");
            ctx.assert_file_content("a", "base");
        }

        #[test]
        fn refuses_an_edit_the_local_branch_would_overwrite() {
            let ctx = repo_with_local_topic_at("feat");
            std::fs::write(ctx.repo_path().join("a"), "edit").unwrap();

            let err = ctx
                .checkout_remote_branch("refs/remotes/origin/topic")
                .unwrap_err();

            assert_eq!(err.code, Code::DirtyWorkdir);
            ctx.assert_head_at("main");
            ctx.assert_file_content("a", "edit");
        }
    }
}

mod listing_remote_branches {
    use super::checking_out_a_remote_branch::{
        repo_with_remote_fetching, repo_with_remote_topic, tip,
    };

    #[test]
    fn lists_a_direct_remote_branch_whose_name_ends_in_head() {
        let ctx = repo_with_remote_topic("origin");
        let repo = ctx.repo();
        let commit = tip(&ctx, "feat");
        repo.reference("refs/remotes/origin/release/HEAD", commit, false, "fetch")
            .unwrap();

        let refs = ctx.list_refs().unwrap();

        let branch = refs
            .remote
            .iter()
            .find(|branch| branch.name == "origin/release/HEAD")
            .expect("the remote branch is listed");
        assert_eq!(branch.remote.as_deref(), Some("origin"));
    }

    #[test]
    fn hides_the_head_alias_of_a_remote_with_a_slash_in_its_name() {
        let ctx = repo_with_remote_topic("my/fork");
        ctx.repo()
            .reference_symbolic(
                "refs/remotes/my/fork/HEAD",
                "refs/remotes/my/fork/topic",
                false,
                "clone",
            )
            .unwrap();

        let refs = ctx.list_refs().unwrap();

        let names: Vec<&str> = refs
            .remote
            .iter()
            .map(|branch| branch.name.as_str())
            .collect();
        assert_eq!(names, ["my/fork/topic"]);
    }

    #[test]
    fn lists_a_symbolic_tracking_ref_outside_the_remote_head_slot() {
        let ctx = repo_with_remote_topic("origin");
        let repo = ctx.repo();
        repo.remote_with_fetch(
            "origin/release",
            "file:///elsewhere",
            "+refs/heads/*:refs/remotes/fork-cache/*",
        )
        .unwrap();
        repo.reference_symbolic(
            "refs/remotes/origin/release/HEAD",
            "refs/remotes/origin/topic",
            false,
            "fixture",
        )
        .unwrap();

        let refs = ctx.list_refs().unwrap();

        let branch = refs
            .remote
            .iter()
            .find(|branch| branch.name == "origin/release/HEAD")
            .expect("the symbolic tracking ref is listed");
        assert_eq!(branch.remote.as_deref(), Some("origin"));
    }

    #[test]
    fn lists_a_symbolic_head_slot_another_remote_fetches_into() {
        let ctx = repo_with_remote_fetching(
            "origin",
            "+refs/heads/*:refs/remotes/cache/*",
            "refs/remotes/cache/topic",
        );
        ctx.repo()
            .reference_symbolic(
                "refs/remotes/cache/HEAD",
                "refs/remotes/cache/topic",
                false,
                "fixture",
            )
            .unwrap();

        let refs = ctx.list_refs().unwrap();

        let branch = refs
            .remote
            .iter()
            .find(|branch| branch.name == "cache/HEAD")
            .expect("the mapped tracking ref is listed");
        assert_eq!(branch.remote.as_deref(), Some("origin"));
    }

    #[test]
    fn omits_a_dangling_symbolic_tracking_ref() {
        let ctx = repo_with_remote_topic("origin");
        ctx.repo()
            .reference_symbolic(
                "refs/remotes/origin/release/HEAD",
                "refs/remotes/origin/missing",
                false,
                "fixture",
            )
            .unwrap();

        let refs = ctx.list_refs().unwrap();

        let names: Vec<&str> = refs
            .remote
            .iter()
            .map(|branch| branch.name.as_str())
            .collect();
        assert_eq!(names, ["origin/topic"]);
    }

    /// The sidebar groups remote branches by this field, and the first "/" in the name
    /// would put `my/fork/topic` under a remote called `my`.
    #[test]
    fn names_the_remote_of_each_remote_branch() {
        let ctx = repo_with_remote_topic("my/fork");

        let refs = ctx.list_refs().unwrap();

        let topic = refs
            .remote
            .iter()
            .find(|b| b.name == "my/fork/topic")
            .expect("the remote branch is listed");
        assert_eq!(topic.remote.as_deref(), Some("my/fork"));
        assert!(refs.local.iter().all(|b| b.remote.is_none()));
    }

    /// libgit2 reads a fetch destination written as `remotes/...` as `refs/remotes/...`.
    #[test]
    fn names_the_remote_of_a_fetch_destination_written_without_refs() {
        let ctx = repo_with_remote_fetching(
            "short",
            "+refs/heads/*:remotes/short/*",
            "refs/remotes/short/topic",
        );

        let refs = ctx.list_refs().unwrap();

        let topic = refs
            .remote
            .iter()
            .find(|b| b.name == "short/topic")
            .expect("the remote branch is listed");
        assert_eq!(topic.remote.as_deref(), Some("short"));
    }

    #[test]
    fn names_no_remote_when_two_remotes_fetch_into_the_ref() {
        let ctx = repo_with_remote_topic("origin");
        ctx.repo()
            .remote_with_fetch(
                "mirror",
                "file:///elsewhere",
                "+refs/heads/*:refs/remotes/origin/*",
            )
            .unwrap();

        let refs = ctx.list_refs().unwrap();

        let topic = refs
            .remote
            .iter()
            .find(|b| b.name == "origin/topic")
            .expect("the remote branch is listed");
        assert_eq!(topic.remote, None);
    }

    #[test]
    fn names_the_remote_when_another_remote_only_pushes_into_the_ref() {
        let ctx = repo_with_remote_topic("origin");
        ctx.repo().remote("backup", "file:///elsewhere").unwrap();
        ctx.repo()
            .remote_add_push("backup", "+refs/remotes/origin/*:refs/remotes/origin/*")
            .unwrap();

        let refs = ctx.list_refs().unwrap();

        let topic = refs
            .remote
            .iter()
            .find(|b| b.name == "origin/topic")
            .expect("the remote branch is listed");
        assert_eq!(topic.remote.as_deref(), Some("origin"));
    }

    #[test]
    fn names_no_remote_for_a_ref_no_remote_fetches_into() {
        let ctx = repo_with_remote_topic("origin");
        let feat = tip(&ctx, "feat");
        ctx.repo()
            .reference("refs/remotes/gone/topic", feat, false, "fetch")
            .unwrap();

        let refs = ctx.list_refs().unwrap();

        let topic = refs
            .remote
            .iter()
            .find(|b| b.name == "gone/topic")
            .expect("the remote branch is listed");
        assert_eq!(topic.remote, None);
    }
}

mod when_another_writer_runs_meanwhile {
    use super::*;
    use common::drivers::staging::unstage_everything;

    fn main_and_feat() -> TestContext {
        TestContext::builder()
            .with_file("README.md", "base")
            .with_commit("Initial commit")
            .with_branch("feat")
            .checkout("feat")
            .with_file("README.md", "feature side")
            .with_commit("Feature edit")
            .checkout("main")
            .build()
    }

    #[test]
    fn checkout_branch_keeps_the_other_writers_file() {
        let mut ctx = main_and_feat();

        ctx.act_while_another_writer_stages("a.txt", |ctx| ctx.checkout_branch("feat"))
            .expect("checkout_branch failed");

        assert_eq!(ctx.paths_staged_over_head(), ["a.txt"]);
    }

    #[test]
    fn fast_forward_to_leaves_only_the_other_writers_file_staged() {
        let mut ctx = main_and_feat();
        let feat = ctx.resolve_ref("feat").unwrap();

        ctx.act_while_another_writer_stages("a.txt", |ctx| ctx.fast_forward_to(&feat))
            .expect("fast_forward_to failed");

        assert_eq!(ctx.paths_staged_over_head(), ["a.txt"]);
    }

    #[test]
    fn checkout_branch_moves_head_before_the_next_writer_reads_it() {
        let mut ctx = main_and_feat();

        ctx.act_then_another_writer_at_release(
            |repo| unstage_everything(repo),
            |ctx| ctx.checkout_branch("feat"),
        )
        .expect("checkout_branch failed");

        assert_eq!(ctx.paths_staged_over_head(), Vec::<String>::new());
    }

    #[test]
    fn checkout_remote_branch_moves_head_before_the_next_writer_reads_it() {
        let mut ctx = super::checking_out_a_remote_branch::repo_with_remote_topic("origin");

        ctx.act_then_another_writer_at_release(
            |repo| unstage_everything(repo),
            |ctx| {
                ctx.checkout_remote_branch("refs/remotes/origin/topic")
                    .map(drop)
            },
        )
        .expect("checkout_remote_branch failed");

        assert_eq!(ctx.paths_staged_over_head(), Vec::<String>::new());
    }
}
