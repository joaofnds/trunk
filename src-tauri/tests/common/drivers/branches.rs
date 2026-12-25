use crate::common::context::TestContext;
use trunk_git::branch::{self, DeletedBranch};
use trunk_git::branch_name::BranchName;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::head;
use trunk_git::resolve;
use trunk_git::worktree::{self, BranchHold, WorktreeRemoval};
use trunk_lib::commands::branches::RefsResponse;
use trunk_lib::operation::merge;

impl TestContext {
    /// List all refs (branches, tags, stashes) in the test repo
    pub(crate) fn list_refs(&self) -> Result<RefsResponse, TrunkError> {
        self.state_map.list_refs(&self.path).map(RefsResponse::from)
    }

    /// Resolve a ref name to its OID string
    pub(crate) fn resolve_ref(&self, ref_name: &str) -> Result<String, TrunkError> {
        resolve::commit_named(&self.repo(), ref_name).map(|oid| oid.to_string())
    }

    /// Checkout a branch by name
    pub(crate) fn checkout_branch(&self, name: &str) -> Result<(), TrunkError> {
        branch::check_out(&self.repo(), &name.parse()?)
    }

    /// Delete a local branch
    pub(crate) fn delete_branch(&self, name: &str) -> Result<DeletedBranch, TrunkError> {
        branch::delete(
            &self.repo(),
            &name.parse()?,
            &self.open_tabs(),
            &self.deletions,
        )
    }

    /// Bring back a branch a delete took, as Undo does with HEAD where it is now
    pub(crate) fn restore_branch(&self, deleted: &DeletedBranch) -> Result<(), TrunkError> {
        self.restore_branch_with_head(deleted, head::commit_id(&self.repo())?)
    }

    /// Bring back a branch a delete took, as Undo does when pressed with HEAD at `seen`
    pub(crate) fn restore_branch_seen_at(
        &self,
        deleted: &DeletedBranch,
        seen: Option<&str>,
    ) -> Result<(), TrunkError> {
        let head = seen.map(|oid| oid.parse().unwrap());
        self.restore_branch_with_head(deleted, head)
    }

    fn restore_branch_with_head(
        &self,
        deleted: &DeletedBranch,
        seen_head: Option<CommitId>,
    ) -> Result<(), TrunkError> {
        branch::restore(&self.repo(), deleted.deletion, seen_head, &self.deletions)
    }

    /// Delete `name` again, as Redo does after an undone delete, only while it is at `tip`
    pub(crate) fn redo_branch_delete(
        &self,
        name: &str,
        tip: &str,
    ) -> Result<DeletedBranch, TrunkError> {
        branch::delete_again(
            &self.repo(),
            &name.parse()?,
            tip.parse()?,
            &self.open_tabs(),
            &self.deletions,
        )
    }

    /// Which worktree holds `name`, and what removing it would lose
    pub(crate) fn branch_hold(&self, name: &str) -> Result<BranchHold, TrunkError> {
        worktree::assess(&self.repo(), &name.parse()?, &self.open_tabs())
    }

    /// Which worktree holds `name`, asked from the worktree at `location`, opened in its own tab
    pub(crate) fn branch_hold_in(
        &mut self,
        location: &std::path::Path,
        name: &str,
    ) -> Result<BranchHold, TrunkError> {
        self.open_in_tab(location);
        worktree::assess(
            &git2::Repository::open(location)?,
            &name.parse()?,
            &self.open_tabs(),
        )
    }

    /// How many commits deleting `name` would leave on no branch, tag or HEAD
    pub(crate) fn commits_only_on(&self, name: &str) -> Result<usize, TrunkError> {
        branch::commits_only_on(&self.repo(), &name.parse()?)
    }

    fn open_tabs(&self) -> Vec<std::path::PathBuf> {
        self.state_map.canonical_locations()
    }

    /// Open `location` in a tab of its own, as the frontend does for another repository
    pub(crate) fn open_in_tab(&mut self, location: &std::path::Path) {
        self.state_map.register(
            location.to_str().unwrap().into(),
            trunk_lib::state::OpenRepo::new(location.to_path_buf()),
        );
    }

    /// Check out a local branch from the worktree at `location`, opened in its own tab
    pub(crate) fn checkout_branch_in(
        &mut self,
        location: &std::path::Path,
        name: &str,
    ) -> Result<(), TrunkError> {
        self.open_in_tab(location);
        branch::check_out(&git2::Repository::open(location)?, &name.parse()?)
    }

    /// Delete a local branch from the worktree at `location`, opened in its own tab
    pub(crate) fn delete_branch_in(
        &mut self,
        location: &std::path::Path,
        name: &str,
    ) -> Result<DeletedBranch, TrunkError> {
        self.open_in_tab(location);
        branch::delete(
            &git2::Repository::open(location)?,
            &name.parse()?,
            &self.open_tabs(),
            &self.deletions,
        )
    }

    /// Delete a local branch, removing the linked worktree the user agreed to remove
    pub(crate) fn delete_branch_removing(
        &self,
        name: &str,
        worktree: &WorktreeRemoval,
    ) -> Result<DeletedBranch, TrunkError> {
        branch::delete_with_worktree(
            &self.repo(),
            &name.parse()?,
            worktree,
            &self.open_tabs(),
            &self.deletions,
        )
    }

    /// Add linked worktree `name` under `worktrees_dir`, checked out on existing `branch`
    pub(crate) fn add_linked_worktree(&self, name: &str, branch: &str) -> std::path::PathBuf {
        let repo = self.repo();
        let path = self.worktrees_dir().join(name);
        let reference = repo
            .find_branch(branch, git2::BranchType::Local)
            .expect("branch for the worktree")
            .into_reference();
        let mut options = git2::WorktreeAddOptions::new();
        options.reference(Some(&reference));
        repo.worktree(name, &path, Some(&options))
            .expect("failed to add worktree");
        path.canonicalize().expect("worktree path")
    }

    /// Rename a local branch
    pub(crate) fn rename_branch(&self, old: &str, new: &str) -> Result<(), TrunkError> {
        branch::rename(&self.repo(), &old.parse()?, new)
    }

    /// Fast-forward merge to a target OID
    pub(crate) fn fast_forward_to(&self, target_oid: &str) -> Result<(), TrunkError> {
        merge::fast_forward(&self.repo(), target_oid.parse()?)
    }

    /// Create a new branch, optionally from a specific OID
    pub(crate) fn create_branch(
        &self,
        name: &str,
        from_oid: Option<&str>,
    ) -> Result<(), TrunkError> {
        branch::create(&self.repo(), name, from_oid.map(str::parse).transpose()?)
    }

    /// Check out remote-tracking ref `remote_ref` as a local branch, returning its name
    pub(crate) fn checkout_remote_branch(
        &self,
        remote_ref: &str,
    ) -> Result<BranchName, TrunkError> {
        branch::check_out_remote(&self.repo(), remote_ref)
    }
}
