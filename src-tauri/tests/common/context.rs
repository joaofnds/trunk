use std::path::Path;
use trunk_git::branch::Deletions;
use trunk_git::test_repo::RepositoryBuilder;
use trunk_lib::repo_path::RepoPath;
use trunk_lib::state::{GraphCache, OpenRepos};

pub(crate) struct TestContext {
    /// Held so the temporary directories outlive the context that names them.
    dir: tempfile::TempDir,
    data_dir: tempfile::TempDir,
    worktrees_dir: tempfile::TempDir,
    pub(crate) path: RepoPath,
    pub(crate) state_map: OpenRepos,
    pub(crate) cache_map: GraphCache,
    pub(crate) deletions: Deletions,
}

impl TestContext {
    /// Entry point for building test fixtures
    pub(crate) const fn builder() -> RepositoryBuilder<Self> {
        RepositoryBuilder::new()
    }

    /// Create a minimal context with an empty git repo (no commits)
    pub(crate) fn new_empty() -> Self {
        let dir = tempfile::tempdir().expect("failed to create tempdir");
        let repo = git2::Repository::init(dir.path()).expect("failed to init repo");

        let mut cfg = repo.config().expect("failed to get config");
        cfg.set_str("user.name", "Test User").unwrap();
        cfg.set_str("user.email", "test@example.com").unwrap();
        drop(cfg);
        drop(repo);

        Self::from(dir)
    }

    /// The key the repository is open under.
    pub(crate) const fn path(&self) -> &RepoPath {
        &self.path
    }

    /// Filesystem path to the temporary repo
    pub(crate) fn repo_path(&self) -> &Path {
        self.dir.path()
    }

    /// Temporary directory standing in for `app_data_dir` in persistence tests.
    pub(crate) fn data_dir(&self) -> &Path {
        self.data_dir.path()
    }

    /// Where linked worktrees of the test repo are created, outside its checkout.
    pub(crate) fn worktrees_dir(&self) -> &Path {
        self.worktrees_dir.path()
    }

    /// Open a fresh `git2::Repository` handle
    pub(crate) fn repo(&self) -> git2::Repository {
        git2::Repository::open(self.dir.path()).unwrap()
    }

    pub(crate) const fn state_map(&self) -> &OpenRepos {
        &self.state_map
    }
}

impl From<tempfile::TempDir> for TestContext {
    fn from(dir: tempfile::TempDir) -> Self {
        let path = RepoPath::from(dir.path().display().to_string());
        let state_map = OpenRepos::from_iter([(path.clone(), dir.path().to_path_buf())]);

        Self {
            dir,
            data_dir: tempfile::tempdir().expect("failed to create data_dir tempdir"),
            worktrees_dir: tempfile::tempdir().expect("failed to create worktrees tempdir"),
            path,
            state_map,
            cache_map: GraphCache::default(),
            deletions: Deletions::default(),
        }
    }
}
