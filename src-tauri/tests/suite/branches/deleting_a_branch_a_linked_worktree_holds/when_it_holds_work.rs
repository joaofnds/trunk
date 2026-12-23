use super::*;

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

                let result = ctx.delete_branch_removing("wt-branch", &removal("wt", &path, false));

                assert_eq!(result.unwrap_err().code, Code::WorktreeAtRisk);
                ctx.assert_branch_exists("wt-branch");
                assert_eq!(snapshot(&ctx, &path), before);
            }

            #[test]
            fn removes_the_worktree_and_the_branch_on_the_go_ahead() {
                let (ctx, path) = arranged();

                let result = ctx.delete_branch_removing("wt-branch", &removal("wt", &path, true));

                assert_eq!(result.map(drop), Ok(()));
                ctx.assert_branch_not_exists("wt-branch");
                assert_eq!(worktree_names(&ctx), Vec::<String>::new());
                assert!(!path.exists());
            }
        }
    };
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
