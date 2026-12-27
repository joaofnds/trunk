use git2::Repository;

use super::{TestRepository, commit_files, stage_path};

impl TestRepository {
    pub(crate) fn commit_submodule(&self, name: &str) {
        self.stage_submodule(name);

        commit_files(&self.repo(), &[]);
    }

    pub(crate) fn stage_submodule(&self, name: &str) {
        let submodule = Repository::init(self.repo_path().join(name)).unwrap();
        commit_files(&submodule, &[("inner.txt", Some("first"))]);

        stage_path(&self.repo(), name);
    }

    pub(crate) fn move_submodule(&self, name: &str) {
        let submodule = Repository::open(self.repo_path().join(name)).unwrap();

        commit_files(&submodule, &[("inner.txt", Some("second"))]);
    }
}
