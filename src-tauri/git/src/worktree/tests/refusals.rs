use std::fs;

use super::fixtures::{
    add_another_worktree, assert_kept_for_the_rebase, assert_refused_and_unchanged, refused,
};
use crate::test_repo::histories::one_commit;
use crate::test_repo::interrupted::{
    continue_the_rebase, start_a_bisect, stop_applying_on_a_conflict, stop_rebasing_to_edit,
};
use crate::test_repo::{HeldBranch, Session, git};
use crate::worktree::Refusal;

mod while_the_worktree_is_rebasing {
    use super::*;

    #[test]
    fn the_branch_and_the_worktree_stay() {
        let held = HeldBranch::new();
        stop_rebasing_to_edit(&held.worktree, &["HEAD~1"]);
        let named = held.session.repository.holder_git_names("held");

        assert_refused_and_unchanged(&held, &refused(Refusal::Rebasing, [named]));
    }

    #[test]
    fn the_branch_and_the_worktree_stay_when_it_applies_patches() {
        let held = HeldBranch::new();
        stop_applying_on_a_conflict(&held.worktree);
        let named = held.session.repository.holder_git_names("held");

        assert_refused_and_unchanged(&held, &refused(Refusal::Rebasing, [named]));
    }

    #[test]
    fn the_rebase_still_finishes() {
        let held = HeldBranch::new();
        stop_rebasing_to_edit(&held.worktree, &["HEAD~1"]);
        held.delete().unwrap_err();

        continue_the_rebase(&held.worktree);

        held.session.repository.assert_branch_exists("held");
    }

    #[test]
    fn the_first_branch_it_will_move_stays() {
        assert_kept_for_the_rebase("side");
    }

    #[test]
    fn the_last_branch_it_will_move_stays() {
        assert_kept_for_the_rebase("later-side");
    }
}

mod when_the_folder_of_the_worktree_is_missing {
    use super::*;

    #[test]
    fn the_branch_stays() {
        let held = HeldBranch::new();
        held.take_the_folder_away();
        let named = held.session.repository.holder_git_names("held");

        assert_refused_and_unchanged(&held, &refused(Refusal::Missing, [named]));
    }

    #[test]
    fn the_branch_stays_while_the_worktree_is_locked() {
        let held = HeldBranch::new();
        fs::write(held.record("locked"), "usb").unwrap();
        held.take_the_folder_away();
        let named = held.session.repository.holder_git_names("held");

        assert_refused_and_unchanged(&held, &refused(Refusal::Missing, [named]));
    }

    #[test]
    fn a_folder_recorded_by_a_relative_path_is_named_as_git_names_it() {
        let session = Session::over(one_commit());
        let repository = &session.repository;
        let worktree = repository.worktrees_dir().join("wt");
        git(repository.repo_path(), &["branch", "held"]);
        git(
            repository.repo_path(),
            &[
                "worktree",
                "add",
                "--relative-paths",
                worktree.to_str().unwrap(),
                "held",
            ],
        );
        let held = HeldBranch { session, worktree };
        held.take_the_folder_away();
        let named = held.session.repository.holder_git_names("held");

        assert_refused_and_unchanged(&held, &refused(Refusal::Missing, [named]));
    }
}

mod when_two_worktrees_use_the_branch {
    use super::*;

    #[test]
    fn both_are_named() {
        let held = HeldBranch::new();
        let second = add_another_worktree(&held);
        held.session.repository.record_as_checked_out("wt2", "held");
        let both = [held.path(), second.display().to_string()];

        assert_refused_and_unchanged(&held, &refused(Refusal::SeveralHolders, both));
    }

    #[test]
    fn both_are_named_when_one_is_missing() {
        let held = HeldBranch::new();
        let second = add_another_worktree(&held);
        held.session.repository.record_as_checked_out("wt2", "held");
        fs::remove_dir_all(&second).unwrap();
        let both = [held.path(), second.display().to_string()];

        assert_refused_and_unchanged(&held, &refused(Refusal::SeveralHolders, both));
    }
}

mod when_the_folder_is_not_the_worktree_the_repository_recorded {
    use super::*;

    #[test]
    fn a_folder_that_points_at_another_worktree_stays() {
        let held = HeldBranch::new();
        let other = add_another_worktree(&held);
        fs::copy(other.join(".git"), held.worktree.join(".git")).unwrap();

        assert_refused_and_unchanged(&held, &refused(Refusal::Mismatched, [held.path()]));
    }

    #[test]
    fn a_folder_recorded_by_a_file_that_points_nowhere_stays() {
        let held = HeldBranch::new();
        let file = held.worktree.join("file.txt");
        fs::write(held.record("gitdir"), format!("{}\n", file.display())).unwrap();

        assert_refused_and_unchanged(&held, &refused(Refusal::Mismatched, [held.path()]));
    }

    #[test]
    fn a_folder_recorded_by_a_file_not_named_git_stays_though_it_points_back() {
        let held = HeldBranch::new();
        let renamed = held.worktree.join("notgit");
        fs::copy(held.worktree.join(".git"), &renamed).unwrap();
        fs::write(held.record("gitdir"), format!("{}\n", renamed.display())).unwrap();

        assert_refused_and_unchanged(&held, &refused(Refusal::Mismatched, [held.path()]));
    }
}

#[test]
fn a_worktree_open_in_a_tab_stays() {
    let mut held = HeldBranch::new();
    held.session.open_tabs.push(held.worktree.clone());

    assert_refused_and_unchanged(&held, &refused(Refusal::OpenInTab, [held.path()]));
}

#[test]
fn a_worktree_with_a_repository_inside_it_open_in_a_tab_stays() {
    let mut held = HeldBranch::new();
    held.session.open_tabs.push(held.worktree.join("inner"));

    assert_refused_and_unchanged(&held, &refused(Refusal::OpenInTab, [held.path()]));
}

#[test]
fn a_branch_the_worktree_is_bisecting_from_stays() {
    let held = HeldBranch::new();
    start_a_bisect(&held.worktree);

    assert_refused_and_unchanged(&held, &refused(Refusal::Bisecting, [held.path()]));
}
