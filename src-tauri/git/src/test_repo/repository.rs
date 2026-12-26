use std::path::Path;

use git2::Repository;
use tempfile::TempDir;

use super::RepositoryBuilder;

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
}

impl From<TempDir> for TestRepository {
    fn from(dir: TempDir) -> Self {
        Self {
            dir,
            worktrees_dir: tempfile::tempdir().expect("a temporary folder can be made"),
        }
    }
}
