use trunk_git::error::Code;

use crate::branches::fixtures::branches::repo_where_feat_changes_a_and_b;
use crate::common::context::TestContext;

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
