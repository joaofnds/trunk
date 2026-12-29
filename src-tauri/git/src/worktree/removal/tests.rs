mod fixtures;

use std::fs;
use std::os::unix::fs::symlink;

use fixtures::{add_a_folder_of, assert_kept_from};

use super::WorktreeRemoval;
use crate::error::Code;
use crate::test_repo::{HeldBranch, HeldMode};

mod when_the_worktree_is_not_the_one_that_was_offered {
    use super::*;

    #[test]
    fn neither_goes() {
        let held = HeldBranch::new();
        let repository = &held.session.repository;
        repository.record_as_checked_out("wt", "main");
        repository.add_linked_worktree("wt2", "held");

        let error = held.accept_the_offer().unwrap_err();

        assert_eq!(error.code, Code::WorktreeChanged);
        assert_eq!(repository.linked_worktrees(), ["wt", "wt2"]);
        assert!(held.worktree.join("file.txt").exists());
    }

    #[test]
    fn one_since_moved_to_another_folder_stays() {
        let held = HeldBranch::new();

        assert_kept_from(
            &held,
            &WorktreeRemoval {
                path: "/before/the/move".into(),
                ..held.removal_despite_warnings()
            },
        );
    }

    #[test]
    fn one_since_made_in_the_same_folder_stays() {
        let held = HeldBranch::new();

        assert_kept_from(
            &held,
            &WorktreeRemoval {
                name: "earlier".into(),
                ..held.removal_despite_warnings()
            },
        );
    }

    #[test]
    fn one_that_may_hold_work_stays_though_the_user_went_ahead_with_another() {
        let held = HeldBranch::new();
        held.write("file.txt", "edited");

        assert_kept_from(
            &held,
            &WorktreeRemoval {
                name: "earlier".into(),
                ..held.removal_despite_warnings()
            },
        );
    }
}

#[test]
fn a_worktree_the_repository_cannot_forget_keeps_its_files_and_its_branch() {
    let held = HeldBranch::new();
    let records = held.record("");
    let _not_writable = HeldMode::new(&records, 0o555, 0o755);

    let error = held.accept_the_offer().unwrap_err();

    assert_eq!(error.code, Code::WorktreeNotRemoved);
    assert!(held.worktree.join("file.txt").exists());
    held.session.repository.assert_branch_exists("held");
}

#[test]
fn a_worktree_recorded_through_a_link_leaves_nothing_in_its_folder() {
    let held = HeldBranch::new();
    let link = held.session.repository.worktrees_dir().join("link");
    symlink(&held.worktree, &link).unwrap();
    fs::write(
        held.record("gitdir"),
        format!("{}\n", link.join(".git").display()),
    )
    .unwrap();

    held.accept_the_offer().unwrap();

    held.assert_gone();
}

mod when_some_of_the_files_cannot_be_deleted {
    use super::*;

    #[test]
    fn the_rest_go_and_the_branch_stays() {
        let held = HeldBranch::new();
        held.write("after.txt", "read after the folder that stays");
        let kept = held.worktree.join("kept");
        fs::create_dir(&kept).unwrap();
        held.write("kept/key.txt", "hidden");
        let _unreadable = HeldMode::new(&kept, 0o000, 0o755);

        let error = held.go_ahead().unwrap_err();

        assert_eq!(error.code, Code::WorktreePartlyRemoved);
        let left: Vec<_> = fs::read_dir(&held.worktree)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        assert_eq!(left, [kept.as_path()]);
        let repository = &held.session.repository;
        repository.assert_branch_exists("held");
        assert_eq!(repository.linked_worktrees(), Vec::<String>::new());
    }

    #[test]
    fn a_folder_that_cannot_be_read_is_named() {
        let held = HeldBranch::new();
        let kept = held.worktree.join("kept");
        fs::create_dir(&kept).unwrap();
        held.write("kept/key.txt", "hidden");
        let _unreadable = HeldMode::new(&kept, 0o000, 0o755);

        let error = held.accept_the_offer().unwrap_err();

        assert_eq!(
            error.message,
            format!(
                "the worktree at {} was unregistered but some files could not be deleted: {}",
                held.path(),
                kept.display()
            )
        );
    }

    #[test]
    fn ten_are_named_of_more() {
        let held = HeldBranch::new();
        let kept = add_a_folder_of(&held, 11);
        let _not_writable = HeldMode::new(&kept, 0o555, 0o755);

        let error = held.go_ahead().unwrap_err();

        let named = error.message.matches("/kept/").count();
        assert_eq!(named, 10);
        assert!(error.message.ends_with(", and more"));
    }

    #[test]
    fn ten_are_all_named() {
        let held = HeldBranch::new();
        let kept = add_a_folder_of(&held, 10);
        let _not_writable = HeldMode::new(&kept, 0o555, 0o755);

        let error = held.go_ahead().unwrap_err();

        let named = error.message.matches("/kept/").count();
        assert_eq!(named, 10);
        assert!(!error.message.contains("more"));
    }
}
