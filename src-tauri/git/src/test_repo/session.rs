use std::path::{Path, PathBuf};

use git2::Repository;

use super::{TestRepository, branch};
use crate::branch::{self, DeletedBranch, Deletions};
use crate::commit_id::CommitId;
use crate::error::TrunkError;
use crate::head;
use crate::worktree::{self, BranchHold, WorktreeRemoval};

/// A repository open in a tab, with the branches deleted from it since.
pub(crate) struct Session {
    pub(crate) repository: TestRepository,
    pub(crate) open_tabs: Vec<PathBuf>,
    deletions: Deletions,
}

impl Session {
    pub(crate) fn over(repository: TestRepository) -> Self {
        Self {
            open_tabs: vec![repository.repo_path().canonicalize().unwrap()],
            repository,
            deletions: Deletions::default(),
        }
    }

    pub(crate) fn delete(&self, name: &str) -> Result<DeletedBranch, TrunkError> {
        self.delete_from(self.repository.repo_path(), name)
    }

    /// Deletes as a tab on the linked worktree at `worktree` does.
    pub(crate) fn delete_from(
        &self,
        worktree: &Path,
        name: &str,
    ) -> Result<DeletedBranch, TrunkError> {
        let repo = Repository::open(worktree).unwrap();

        branch::delete(&repo, &branch(name), &self.open_tabs, &self.deletions)
    }

    pub(crate) fn delete_with(
        &self,
        name: &str,
        worktree: &WorktreeRemoval,
    ) -> Result<DeletedBranch, TrunkError> {
        branch::delete_with_worktree(
            &self.repository.repo(),
            &branch(name),
            worktree,
            &self.open_tabs,
            &self.deletions,
        )
    }

    pub(crate) fn delete_again(
        &self,
        deleted: &DeletedBranch,
    ) -> Result<DeletedBranch, TrunkError> {
        branch::delete_again(
            &self.repository.repo(),
            &deleted.name,
            deleted.tip,
            &self.open_tabs,
            &self.deletions,
        )
    }

    pub(crate) fn restore(&self, deleted: &DeletedBranch) -> Result<(), TrunkError> {
        let head = head::commit_id(&self.repository.repo()).unwrap();

        self.restore_seen_at(deleted, head)
    }

    /// Restores where HEAD was at `head` when Undo was pressed.
    pub(crate) fn restore_seen_at(
        &self,
        deleted: &DeletedBranch,
        head: Option<CommitId>,
    ) -> Result<(), TrunkError> {
        branch::restore(
            &self.repository.repo(),
            deleted.deletion,
            head,
            &self.deletions,
        )
    }

    pub(crate) fn assess(&self, name: &str) -> Result<BranchHold, TrunkError> {
        self.assess_from(self.repository.repo_path(), name)
    }

    /// What holds `name`, as a tab on the linked worktree at `worktree` asks.
    pub(crate) fn assess_from(
        &self,
        worktree: &Path,
        name: &str,
    ) -> Result<BranchHold, TrunkError> {
        let repo = Repository::open(worktree).unwrap();

        worktree::assess(&repo, &branch(name), &self.open_tabs)
    }
}
