use std::ops::Deref;
use std::path::Path;

use tempfile::TempDir;
use trunk_git::branch::Deletions;
use trunk_git::test_repo::{RepositoryBuilder, TestRepository};
use trunk_lib::repo_path::RepoPath;
use trunk_lib::state::{GraphCache, OpenRepos};

pub(crate) struct TestContext {
    repository: TestRepository,
    data_dir: TempDir,
    pub(crate) path: RepoPath,
    pub(crate) state_map: OpenRepos,
    pub(crate) cache_map: GraphCache,
    pub(crate) deletions: Deletions,
}

impl TestContext {
    pub(crate) const fn builder() -> RepositoryBuilder<Self> {
        RepositoryBuilder::new()
    }

    pub(crate) fn new_empty() -> Self {
        Self::builder().build()
    }

    pub(crate) const fn path(&self) -> &RepoPath {
        &self.path
    }

    pub(crate) fn data_dir(&self) -> &Path {
        self.data_dir.path()
    }

    pub(crate) const fn state_map(&self) -> &OpenRepos {
        &self.state_map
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
        let path = RepoPath::from(dir.path().display().to_string());
        let state_map = OpenRepos::from_iter([(path.clone(), dir.path().to_path_buf())]);

        Self {
            repository: dir.into(),
            data_dir: tempfile::tempdir().expect("a temporary folder can be made"),
            path,
            state_map,
            cache_map: GraphCache::default(),
            deletions: Deletions::default(),
        }
    }
}
