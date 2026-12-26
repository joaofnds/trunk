use crate::error::Code;
use crate::test_repo::HeldBranch;

#[test]
fn the_worktree_and_then_the_branch_are_gone() {
    let held = HeldBranch::new();

    held.accept_the_offer().unwrap();

    held.assert_gone();
}

#[test]
fn the_branch_stays_unless_its_worktree_goes_with_it() {
    let held = HeldBranch::new();

    let error = held.delete().unwrap_err();

    assert_eq!(error.code, Code::WorktreeChanged);
    held.session.repository.assert_branch_exists("held");
}

#[test]
fn the_worktree_stays_when_the_branch_is_already_gone() {
    let held = HeldBranch::new();
    let repo = held.session.repository.repo();
    let mut branch = repo.find_reference("refs/heads/held").unwrap();
    branch.delete().unwrap();

    let error = held.go_ahead().unwrap_err();

    assert_eq!(error.code, Code::GitNotFound);
    assert_eq!(held.session.repository.linked_worktrees(), ["wt"]);
}

#[test]
fn a_branch_that_stays_after_its_worktree_went_is_reported_as_that() {
    let held = HeldBranch::new();
    let _held = held.session.repository.hold_branch("held");

    let error = held.accept_the_offer().unwrap_err();

    assert_eq!(error.code, Code::BranchNotDeleted);
    assert!(!held.worktree.exists());
    held.session.repository.assert_branch_exists("held");
}
