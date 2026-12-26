use std::path::Path;

use git2::Repository;
use tempfile::TempDir;
use trunk_git::test_repo::RepositoryBuilder;

pub(crate) struct TestContext {
    /// Held so the folders outlive the context that names them.
    repository: TempDir,
    data_dir: TempDir,
}

impl TestContext {
    pub(crate) const fn builder() -> RepositoryBuilder<Self> {
        RepositoryBuilder::new()
    }

    pub(crate) fn new_empty() -> Self {
        let repository = tempfile::tempdir().unwrap();
        Repository::init(repository.path()).unwrap();

        Self::from(repository)
    }

    pub(crate) fn repo_path(&self) -> &Path {
        self.repository.path()
    }

    pub(crate) fn data_dir(&self) -> &Path {
        self.data_dir.path()
    }

    pub(crate) fn repo(&self) -> Repository {
        Repository::open(self.repository.path()).unwrap()
    }
}

impl From<TempDir> for TestContext {
    fn from(repository: TempDir) -> Self {
        Self {
            repository,
            data_dir: tempfile::tempdir().expect("a temporary folder can be made"),
        }
    }
}
