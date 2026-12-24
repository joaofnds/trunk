use std::fs;
use std::path::PathBuf;

use git2::Signature;
use trunk_git::test_repo::commit_files_as;

use crate::support;

pub(crate) struct BenchRepo {
    dir: tempfile::TempDir,
}

impl BenchRepo {
    /// A repository whose one file, `name`, is committed holding `contents`.
    pub(crate) fn committed(name: &str, contents: &str) -> Self {
        let signature = Signature::now("Bench", "bench@test.com").unwrap();

        Self::committed_by(&signature, name, contents)
    }

    pub(crate) fn committed_by(signature: &Signature<'_>, name: &str, contents: &str) -> Self {
        let (dir, repo) = support::init_repo_on_main();
        commit_files_as(
            &repo,
            &[(name, Some(contents))],
            signature,
            "Initial commit",
        );

        Self { dir }
    }

    pub(crate) const fn holding(dir: tempfile::TempDir) -> Self {
        Self { dir }
    }

    /// The same repository with `name` rewritten in its working tree alone.
    pub(crate) fn edited(self, name: &str, contents: &str) -> Self {
        fs::write(self.file(name), contents).unwrap();

        self
    }

    pub(crate) fn file(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    pub(crate) fn path(&self) -> PathBuf {
        self.dir.path().to_path_buf()
    }

    pub(crate) fn open(&self) -> git2::Repository {
        git2::Repository::open(self.dir.path()).unwrap()
    }
}
