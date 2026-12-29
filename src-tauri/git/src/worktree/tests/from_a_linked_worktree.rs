use git2::Repository;

use super::fixtures::{add_another_worktree, assert_main_kept};
use crate::error::Code;
use crate::test_repo::interrupted::stop_rebasing_to_edit;
use crate::test_repo::{HeldBranch, branch};
use crate::worktree::{Refusal, remove};

#[test]
fn a_branch_the_main_worktree_has_checked_out_stays() {
    let held = HeldBranch::new();

    assert_main_kept(&held, Refusal::CheckedOut);
}

#[test]
fn a_branch_the_main_worktree_is_rebasing_stays() {
    let held = HeldBranch::new();
    stop_rebasing_to_edit(held.session.repository.repo_path(), &["HEAD~1"]);

    assert_main_kept(&held, Refusal::Rebasing);
}

#[test]
fn a_worktree_stays_when_the_main_one_has_its_branch_checked_out_too() {
    let held = HeldBranch::new();
    let third = Repository::open(add_another_worktree(&held)).unwrap();
    held.session.repository.record_as_checked_out("wt", "main");

    let error = remove(
        &third,
        &branch("main"),
        &held.removal_despite_warnings(),
        &[],
    )
    .unwrap_err();

    assert_eq!(error.code, Code::WorktreeRefused);
    assert!(held.worktree.join("file.txt").exists());
}
