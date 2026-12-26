use std::fs;
use std::path::Path;

use git2::Repository;
use tempfile::TempDir;

use super::RepositoryBuilder;
#[cfg(test)]
use crate::commit::{Commit, summary};
use crate::commit_id::CommitId;
use crate::error::TrunkError;
use crate::resolve;

pub struct TestRepository {
    /// Held so the folders outlive the test that names them.
    dir: TempDir,
    worktrees_dir: TempDir,
}

impl TestRepository {
    #[must_use]
    pub const fn builder() -> RepositoryBuilder<Self> {
        RepositoryBuilder::new()
    }

    /// # Panics
    ///
    /// When the temporary directory or a write to it fails.
    #[must_use]
    pub fn new_empty() -> Self {
        Self::builder().build()
    }

    #[must_use]
    pub fn repo_path(&self) -> &Path {
        self.dir.path()
    }

    /// An empty folder outside the repository, for a linked worktree.
    #[must_use]
    pub fn worktrees_dir(&self) -> &Path {
        self.worktrees_dir.path()
    }

    /// The repository opened anew, holding nothing an earlier read left in memory.
    ///
    /// # Panics
    ///
    /// When it will not open.
    #[must_use]
    pub fn repo(&self) -> Repository {
        Repository::open(self.dir.path()).unwrap()
    }

    /// The id of the commit `name` names.
    ///
    /// # Errors
    ///
    /// When it names none.
    pub fn resolve_ref(&self, name: &str) -> Result<String, TrunkError> {
        resolve::commit_named(&self.repo(), name).map(|oid| oid.to_string())
    }

    /// # Panics
    ///
    /// When `name` names no commit.
    #[must_use]
    pub fn id_of(&self, name: &str) -> CommitId {
        resolve::commit_named(&self.repo(), name).unwrap()
    }

    #[cfg(test)]
    pub(crate) fn commit_at(&self, name: &str) -> Commit {
        let repo = self.repo();

        Commit::of(&repo.find_commit(self.id_of(name).oid()).unwrap())
    }

    /// The summaries of the `newest` commits HEAD reaches, the newest first.
    #[cfg(test)]
    pub(crate) fn summaries(&self, newest: usize) -> Vec<String> {
        let repo = self.repo();
        let mut reached = repo.revwalk().unwrap();
        reached.push_head().unwrap();

        reached
            .take(newest)
            .map(|oid| summary(&repo.find_commit(oid.unwrap()).unwrap()))
            .collect()
    }

    /// Writes `path` in the working tree, with the folders above it, and stages nothing.
    ///
    /// # Panics
    ///
    /// When the write fails.
    pub fn write(&self, path: &str, content: impl AsRef<[u8]>) {
        let file = self.repo_path().join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, content).unwrap();
    }

    /// # Panics
    ///
    /// When a setting cannot be written.
    pub fn set_config(&self, settings: &[(&str, &str)]) {
        let mut config = self.repo().config().unwrap();
        for (name, value) in settings {
            config.set_str(name, value).unwrap();
        }
    }

    /// Moves `files` to another folder and makes that folder the working tree, so the one
    /// that holds `.git` is no longer it.
    ///
    /// # Panics
    ///
    /// When a file will not move or the setting cannot be written.
    pub fn move_working_tree_out(&self, files: &[&str]) {
        let elsewhere = self.worktrees_dir().canonicalize().unwrap();
        for file in files {
            fs::rename(self.repo_path().join(file), elsewhere.join(file)).unwrap();
        }

        self.set_config(&[("core.worktree", elsewhere.to_str().unwrap())]);
    }
}

impl From<TempDir> for TestRepository {
    fn from(dir: TempDir) -> Self {
        Self {
            dir,
            worktrees_dir: tempfile::tempdir().expect("a temporary folder can be made"),
        }
    }
}
