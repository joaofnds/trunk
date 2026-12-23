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

    assert_held_by_a_rebase(&ctx, "side");
    assert_held_by_a_rebase(&ctx, "later-side");
}

fn assert_held_by_a_rebase(ctx: &TestContext, branch: &str) {
    let named = path_git_names(ctx, branch);

    let hold = ctx.branch_hold(branch).unwrap();
    let result = ctx.delete_branch(branch);

    assert_eq!(
        hold,
        BranchHold::Refuse {
            paths: vec![named],
            reason: Refusal::Rebasing,
        }
    );
    assert_eq!(result.unwrap_err().code, Code::WorktreeChanged);
    ctx.assert_branch_exists(branch);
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
