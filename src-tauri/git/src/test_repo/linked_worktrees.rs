use std::path::PathBuf;

use git2::{BranchType, Repository, WorktreeAddOptions};

use super::TestRepository;

impl TestRepository {
    /// A linked worktree `name` with `branch` checked out, and the folder it is in.
    pub(crate) fn add_linked_worktree(&self, name: &str, branch: &str) -> PathBuf {
        let repo = self.repo();
        let branch = repo.find_branch(branch, BranchType::Local).unwrap();
        let path = self.worktrees_dir().join(name);
        repo.worktree(
            name,
            &path,
            Some(WorktreeAddOptions::new().reference(Some(branch.get()))),
        )
        .unwrap();

        path.canonicalize().unwrap()
    }

    /// What the repository keeps of the linked worktree `name`.
    pub(crate) fn worktree_records(&self, name: &str) -> PathBuf {
        self.repo().commondir().join("worktrees").join(name)
    }
}

pub(crate) fn branch_checked_out_in(worktree: &PathBuf) -> String {
    let repo = Repository::open(worktree).unwrap();
    let head = repo.head().unwrap();

    head.shorthand().unwrap().to_owned()
}
