use std::path::PathBuf;

use git2::BranchType;
use serde::Serialize;
use ts_rs::TS;

use super::deletions::{Deletion, Deletions};
use super::settings_edit::{Settings, SettingsEdit};
use crate::branch_name::BranchName;
use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};
use crate::repository::head_target;
use crate::worktree::{self, WorktreeRemoval};

/// A local branch as its delete found it. An undo names the delete by `deletion`, and
/// the backend puts the branch back with the settings it kept under that number.
#[derive(Debug, Serialize, Clone, PartialEq, Eq, TS)]
pub struct DeletedBranch {
    pub deletion: u64,
    pub name: BranchName,
    pub tip: CommitId,
    /// Where HEAD was when the branch went, or None on an unborn HEAD. Undo takes the
    /// delete back before a commit only while HEAD is still here.
    pub head_oid: Option<CommitId>,
}

/// Delete a local branch, keeping its settings in `deletions` for an undo to put back.
/// `open_tabs` are the locations of the repositories open in Trunk.
///
/// # Errors
///
/// Returns `cannot_delete_head` when `name` is the checked-out branch, `worktree_changed`
/// when a worktree has the branch checked out or is rebasing or bisecting it, and the git
/// error when the branch is missing or it or its settings will not delete.
pub fn delete(
    repo: &git2::Repository,
    name: &BranchName,
    open_tabs: &[PathBuf],
    deletions: &Deletions,
) -> Result<DeletedBranch, TrunkError> {
    let branch = repo.find_branch(name.as_str(), BranchType::Local)?;

    Doomed::new(repo, branch, name)?.delete(open_tabs, deletions)
}

/// As [`delete`], once the linked worktree that holds the branch is gone. `worktree` is the
/// one the user agreed to remove.
///
/// # Errors
///
/// Returns every error [`delete`] and [`worktree::remove`] name, and `branch_not_deleted`
/// when the worktree went but the branch would not.
pub fn delete_with_worktree(
    repo: &git2::Repository,
    name: &BranchName,
    worktree: &WorktreeRemoval,
    open_tabs: &[PathBuf],
    deletions: &Deletions,
) -> Result<DeletedBranch, TrunkError> {
    let branch = repo.find_branch(name.as_str(), BranchType::Local)?;
    let doomed = Doomed::new(repo, branch, name)?;

    worktree::remove(repo, name, worktree, open_tabs)?;
    doomed.delete(open_tabs, deletions).map_err(|error| {
        TrunkError::new(
            Code::BranchNotDeleted,
            format!(
                "the worktree at {} was removed but the branch could not be deleted: {}",
                worktree.path, error.message
            ),
        )
    })
}

/// Delete `name` again after an undo restored it, while it still points at `expected_tip`.
///
/// The delete itself refuses a ref that moved after that check, since libgit2 deletes a
/// ref only while it holds the value it was read with.
///
/// # Errors
///
/// Returns `redo_missing` when the branch is gone, `redo_stale` when it has moved, since
/// the redo would take commits the undone delete never held, and every error [`delete`]
/// names.
pub fn delete_again(
    repo: &git2::Repository,
    name: &BranchName,
    expected_tip: CommitId,
    open_tabs: &[PathBuf],
    deletions: &Deletions,
) -> Result<DeletedBranch, TrunkError> {
    let stale = || {
        TrunkError::new(
            Code::RedoStale,
            format!("The branch '{name}' has moved since the undo, so it was not deleted"),
        )
    };
    let branch = match repo.find_branch(name.as_str(), BranchType::Local) {
        Ok(branch) => branch,
        Err(error) if error.code() == git2::ErrorCode::NotFound => {
            return Err(TrunkError::new(
                Code::RedoMissing,
                format!("The branch '{name}' is already gone"),
            ));
        }
        Err(error) => return Err(error.into()),
    };
    if branch.get().peel_to_commit()?.id() != expected_tip.oid() {
        return Err(stale());
    }

    Doomed::new(repo, branch, name)?
        .delete(open_tabs, deletions)
        .map_err(|error| {
            if error.code == Code::GitModified {
                stale()
            } else {
                error
            }
        })
}

/// A branch about to be deleted, with what an undo needs to know about it.
struct Doomed<'a> {
    repo: &'a git2::Repository,
    branch: git2::Branch<'a>,
    name: &'a BranchName,
    tip: CommitId,
    head: Option<CommitId>,
}

impl<'a> Doomed<'a> {
    fn new(
        repo: &'a git2::Repository,
        branch: git2::Branch<'a>,
        name: &'a BranchName,
    ) -> Result<Self, TrunkError> {
        let head_name = repo
            .head()
            .ok()
            .and_then(|h| h.shorthand().ok().map(str::to_owned));
        if head_name.as_deref() == Some(name.as_str()) {
            return Err(TrunkError::new(
                Code::CannotDeleteHead,
                "Cannot delete the currently checked-out branch",
            ));
        }

        Ok(Self {
            repo,
            tip: branch.get().peel_to_commit()?.id().into(),
            branch,
            name,
            head: head_target(repo)?,
        })
    }

    fn delete(
        mut self,
        open_tabs: &[PathBuf],
        deletions: &Deletions,
    ) -> Result<DeletedBranch, TrunkError> {
        let settings = self.delete_unused(open_tabs)?;

        let deletion = deletions.keep(Deletion {
            git_dir: self.repo.path().to_path_buf(),
            name: self.name.clone(),
            tip: self.tip,
            settings,
        });
        Ok(DeletedBranch {
            deletion,
            name: self.name.clone(),
            tip: self.tip,
            head_oid: self.head,
        })
    }

    /// Delete the branch and its settings, handing the settings back, refusing while any
    /// worktree has it checked out or is rebasing or bisecting it, as git does.
    fn delete_unused(&mut self, open_tabs: &[PathBuf]) -> Result<Settings, TrunkError> {
        worktree::ensure_not_held(self.repo, self.name, open_tabs)?;

        SettingsEdit::apply(self.repo, |edit| {
            let settings = edit.clear(self.name)?;
            self.branch.get_mut().delete()?;
            Ok(settings)
        })
    }
}
