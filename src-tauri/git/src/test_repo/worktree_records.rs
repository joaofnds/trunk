use std::fs;
use std::path::PathBuf;

use git2::Repository;

use super::TestRepository;
use crate::child;

impl TestRepository {
    /// What the repository keeps of the linked worktree `name`.
    pub(crate) fn worktree_records(&self, name: &str) -> PathBuf {
        self.repo().commondir().join("worktrees").join(name)
    }

    pub(crate) fn linked_worktrees(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .repo()
            .worktrees()
            .unwrap()
            .iter()
            .map(|name| name.unwrap().unwrap().to_owned())
            .collect();
        names.sort();

        names
    }

    /// Makes git take the linked worktree `name` for one with `branch` checked out.
    pub(crate) fn record_as_checked_out(&self, name: &str, branch: &str) {
        let head = self.worktree_records(name).join("HEAD");

        fs::write(head, format!("ref: refs/heads/{branch}\n")).unwrap();
    }

    /// The folder git says uses `branch` as it refuses to delete it.
    pub(crate) fn holder_git_names(&self, branch: &str) -> String {
        let refused = child::command("git")
            .args(["branch", "--delete", "--force", branch])
            .current_dir(self.repo_path())
            .env("LC_ALL", "C")
            .output()
            .unwrap();
        let reason = String::from_utf8(refused.stderr).unwrap();
        let (_, named) = reason.split_once("used by worktree at '").expect(&reason);

        named.split('\'').next().unwrap().to_owned()
    }
}

pub(crate) fn branch_checked_out_in(worktree: &PathBuf) -> String {
    let repo = Repository::open(worktree).unwrap();
    let head = repo.head().unwrap();

    head.shorthand().unwrap().to_owned()
}
