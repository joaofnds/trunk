use std::ops::Deref;
use std::path::Path;

use tempfile::TempDir;
use trunk_git::test_repo::{RepositoryBuilder, TestRepository};

pub(crate) struct TestContext {
    repository: TestRepository,
    data_dir: TempDir,
}

impl TestContext {
    pub(crate) const fn builder() -> RepositoryBuilder<Self> {
        RepositoryBuilder::new()
    }

    pub(crate) fn new_empty() -> Self {
        Self::builder().build()
    }

    pub(crate) fn data_dir(&self) -> &Path {
        self.data_dir.path()
    }
}

impl Deref for TestContext {
    type Target = TestRepository;

    fn deref(&self) -> &TestRepository {
        &self.repository
    }
}

impl From<TempDir> for TestContext {
    fn from(dir: TempDir) -> Self {
        Self {
            repository: dir.into(),
            data_dir: tempfile::tempdir().expect("a temporary folder can be made"),
        }
    }
}
