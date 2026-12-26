use std::fs;
use std::path::{Path, PathBuf};

use crate::error::Code;
use crate::test_repo::interrupted::{commit_an_edit, stop_rebasing_to_edit};
use crate::test_repo::{HeldBranch, HeldMode, git};
use crate::worktree::{BranchHold, Refusal};

pub(crate) fn refused<const N: usize>(reason: Refusal, paths: [String; N]) -> BranchHold {
    BranchHold::Refuse {
        paths: paths.into(),
        reason,
    }
}

#[track_caller]
pub(crate) fn assert_refused_and_unchanged(held: &HeldBranch, expected: &BranchHold) {
    assert_unchanged_by_a_refusal(held, expected, Code::WorktreeRefused);
}

#[track_caller]
pub(crate) fn assert_in_use_and_unchanged(held: &HeldBranch) {
    let expected = refused(Refusal::InUse, [held.path()]);

    assert_unchanged_by_a_refusal(held, &expected, Code::WorktreeInUse);
}

#[track_caller]
fn assert_unchanged_by_a_refusal(held: &HeldBranch, expected: &BranchHold, code: Code) {
    let before = held.contents();

    let assessed = held.assess().unwrap();
    let deleted = held.delete().unwrap_err();
    let removed = held.go_ahead().unwrap_err();

    assert_eq!(assessed, *expected);
    assert_eq!(deleted.code, Code::WorktreeChanged);
    assert_eq!(removed.code, code);
    held.session.repository.assert_branch_exists("held");
    assert_eq!(held.contents(), before);
}

#[track_caller]
pub(crate) fn assert_kept_while_unreadable(held: &HeldBranch, record: &str) {
    let record = held.record(record);
    let unreadable = HeldMode::new(&record, 0o000, 0o644);

    let assessed = held.assess();
    let deleted = held.delete();
    drop(unreadable);

    assert_eq!(assessed.unwrap_err().code, Code::IoError);
    assert_eq!(deleted.unwrap_err().code, Code::IoError);
    held.session.repository.assert_branch_exists("held");
}

#[track_caller]
pub(crate) fn assert_main_kept(held: &HeldBranch, reason: Refusal) {
    let repository = &held.session.repository;
    let main_worktree = repository.repo_path().canonicalize().unwrap();

    let assessed = held.session.assess_from(&held.worktree, "main").unwrap();
    let error = held
        .session
        .delete_from(&held.worktree, "main")
        .unwrap_err();

    assert_eq!(
        assessed,
        refused(reason, [main_worktree.display().to_string()])
    );
    assert_eq!(error.code, Code::WorktreeChanged);
    repository.assert_branch_exists("main");
}

#[track_caller]
pub(crate) fn assert_kept_for_the_rebase(branch: &str) {
    let session = rebasing_over_two_more_branches().session;
    let named = session.repository.holder_git_names(branch);

    let assessed = session.assess(branch).unwrap();
    let error = session.delete(branch).unwrap_err();

    assert_eq!(assessed, refused(Refusal::Rebasing, [named]));
    assert_eq!(error.code, Code::WorktreeChanged);
    session.repository.assert_branch_exists(branch);
}

/// A second linked worktree, `wt2`, with a branch of its own checked out.
pub(crate) fn add_another_worktree(held: &HeldBranch) -> PathBuf {
    let repository = &held.session.repository;
    git(repository.repo_path(), &["branch", "other"]);

    repository.add_linked_worktree("wt2", "other")
}

/// The worktree in the middle of a rebase of `held`, which moves `side` and `later-side`,
/// the two commits below it, as well.
fn rebasing_over_two_more_branches() -> HeldBranch {
    let held = HeldBranch::new();
    for side in ["side", "later-side"] {
        commit_an_edit(&held.worktree, side);
        git(&held.worktree, &["branch", side]);
    }
    stop_rebasing_to_edit(&held.worktree, &["--update-refs", "HEAD~4"]);

    held
}

pub(crate) fn name_each_other_by_relative_paths(held: &HeldBranch) {
    let records = held.record("").canonicalize().unwrap();
    let to_the_worktree = relative(&records, &held.worktree.join(".git"));
    let to_the_records = relative(&held.worktree, &records);

    fs::write(
        held.record("gitdir"),
        format!("{}\n", to_the_worktree.display()),
    )
    .unwrap();
    held.write(".git", &format!("gitdir: {}\n", to_the_records.display()));
}

fn relative(from: &Path, to: &Path) -> PathBuf {
    let shared = from
        .components()
        .zip(to.components())
        .take_while(|(from, to)| from == to)
        .count();
    let up = from.components().skip(shared).map(|_| "..");

    up.map(PathBuf::from)
        .chain(
            to.components()
                .skip(shared)
                .map(|down| down.as_os_str().into()),
        )
        .collect()
}
