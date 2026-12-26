use git2::Repository;

use super::{TestRepository, commit_files, stage_path};

impl TestRepository {
    /// Commits a submodule at `name`, a repository of its own with one commit.
    ///
    /// # Panics
    ///
    /// When a write fails.
    pub fn commit_submodule(&self, name: &str) {
        self.stage_submodule(name);

        commit_files(&self.repo(), &[]);
    }

    /// Stages a submodule at `name`, a repository of its own with one commit.
    ///
    /// # Panics
    ///
    /// When a write fails.
    pub fn stage_submodule(&self, name: &str) {
        let submodule = Repository::init(self.repo_path().join(name)).unwrap();
        commit_files(&submodule, &[("inner.txt", Some("first"))]);

        stage_path(&self.repo(), name);
    }

    /// Commits in the submodule at `name`, which the index then holds an older commit of.
    ///
    /// # Panics
    ///
    /// When there is no submodule at `name`, or a write fails.
    pub fn move_submodule(&self, name: &str) {
        let submodule = Repository::open(self.repo_path().join(name)).unwrap();

        commit_files(&submodule, &[("inner.txt", Some("second"))]);
    }
}
