mod fixtures;
mod from_a_linked_worktree;
mod in_the_main_worktree;
mod refusals;

use std::fs;

use fixtures::{assert_kept_while_unreadable, name_each_other_by_relative_paths};

use super::BranchHold;
use crate::test_repo::histories::one_commit;
use crate::test_repo::{HeldBranch, Session, TestRepository, git};

#[test]
fn a_branch_no_worktree_uses_is_not_held() {
    let session = Session::over(one_commit());
    git(session.repository.repo_path(), &["branch", "lonely"]);

    let assessed = session.assess("lonely").unwrap();

    assert_eq!(assessed, BranchHold::NotHeld);
}

#[test]
fn a_clean_linked_worktree_is_offered_for_removal() {
    let held = HeldBranch::new();

    let assessed = held.assess().unwrap();

    assert_eq!(assessed, held.offered());
}

#[test]
fn a_clean_sparse_worktree_is_offered_for_removal() {
    let held = HeldBranch::over(
        TestRepository::builder()
            .with_file("file.txt", "hello")
            .with_file("out/left.txt", "outside the cone")
            .with_commit("Initial commit")
            .build(),
    );
    git(&held.worktree, &["sparse-checkout", "set", "keep"]);

    let assessed = held.assess().unwrap();

    assert!(!held.worktree.join("out/left.txt").exists());
    assert_eq!(assessed, held.offered());
}

#[test]
fn a_worktree_recorded_by_relative_paths_is_offered_for_removal() {
    let held = HeldBranch::new();
    name_each_other_by_relative_paths(&held);

    let assessed = held.assess().unwrap();

    assert_eq!(assessed, held.offered());
}

#[test]
fn a_branch_whose_name_is_not_utf8_is_not_taken_for_its_lossy_spelling() {
    let held = HeldBranch::new();
    fs::write(held.record("HEAD"), b"ref: refs/heads/caf\xE9\n").unwrap();
    git(
        held.session.repository.repo_path(),
        &["branch", "caf\u{FFFD}"],
    );

    let assessed = held.session.assess("caf\u{FFFD}").unwrap();

    assert_eq!(assessed, BranchHold::NotHeld);
}

mod what_cannot_be_told {
    use super::*;

    #[test]
    fn keeps_the_branch_when_what_the_worktree_has_checked_out_will_not_read() {
        let held = HeldBranch::new();

        assert_kept_while_unreadable(&held, "HEAD");
    }

    #[test]
    fn keeps_the_branch_when_where_the_worktree_is_will_not_read() {
        let held = HeldBranch::new();

        assert_kept_while_unreadable(&held, "gitdir");
    }
}
