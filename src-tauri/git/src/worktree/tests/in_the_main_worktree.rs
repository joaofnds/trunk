use super::fixtures::refused;
use crate::error::Code;
use crate::test_repo::histories::one_commit;
use crate::test_repo::interrupted::{continue_the_rebase, start_a_bisect, stop_rebasing_to_edit};
use crate::test_repo::{HeldBranch, Session};
use crate::worktree::Refusal;

#[test]
fn a_branch_being_rebased_stays_and_the_rebase_still_finishes() {
    let session = Session::over(one_commit());
    let main_worktree = session.repository.repo_path();
    stop_rebasing_to_edit(main_worktree, &["HEAD~1"]);

    let assessed = session.assess("main").unwrap();
    let error = session.delete("main").unwrap_err();
    continue_the_rebase(main_worktree);

    let named = main_worktree.canonicalize().unwrap().display().to_string();
    assert_eq!(assessed, refused(Refusal::Rebasing, [named]));
    assert_eq!(error.code, Code::WorktreeChanged);
    session.repository.assert_branch_exists("main");
}

#[test]
fn a_branch_being_bisected_from_stays() {
    let session = Session::over(one_commit());
    let main_worktree = session.repository.repo_path();
    start_a_bisect(main_worktree);

    let assessed = session.assess("main").unwrap();
    let error = session.delete("main").unwrap_err();

    let named = main_worktree.canonicalize().unwrap().display().to_string();
    assert_eq!(assessed, refused(Refusal::Bisecting, [named]));
    assert_eq!(error.code, Code::WorktreeChanged);
    session.repository.assert_branch_exists("main");
}

#[test]
fn a_branch_a_linked_worktree_has_checked_out_too_leaves_both() {
    let held = HeldBranch::new();
    let repository = &held.session.repository;
    repository.record_as_checked_out("wt", "main");
    let main_worktree = repository.repo_path().canonicalize().unwrap();
    let mut both = [main_worktree.display().to_string(), held.path()];
    both.sort();

    let assessed = held.session.assess("main").unwrap();
    let error = held
        .session
        .delete_with("main", &held.removal_despite_warnings())
        .unwrap_err();

    assert_eq!(assessed, refused(Refusal::SeveralHolders, both));
    assert_eq!(error.code, Code::CannotDeleteHead);
    assert_eq!(repository.linked_worktrees(), ["wt"]);
}
