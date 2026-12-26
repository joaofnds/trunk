use std::path::PathBuf;

use git2::{BranchType, WorktreeAddOptions};

use super::TestRepository;

impl TestRepository {
    /// Adds a linked worktree `name` with `branch` checked out, and answers its folder.
    ///
    /// # Panics
    ///
    /// When there is no such branch, or a write fails.
    #[expect(
        clippy::must_use_candidate,
        reason = "a test that only needs the branch held has no use for the folder"
    )]
    pub fn add_linked_worktree(&self, name: &str, branch: &str) -> PathBuf {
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
}
