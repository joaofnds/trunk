use std::path::PathBuf;

use git2::{BranchType, Oid, Repository};
use tempfile::TempDir;

use crate::refs::tests::commits::{commit_file, fixture_on_main};
use crate::refs::{AheadBehindMemo, list};

pub(super) struct Tracking {
    dir: TempDir,
    pub(super) middle: Oid,
    pub(super) tip: Oid,
}

impl Tracking {
    pub(super) fn new() -> Self {
        let (dir, repo) = fixture_on_main();
        let published = commit_file(&repo, "a", "1");
        repo.remote("origin", "https://example.invalid/repo.git")
            .unwrap();
        repo.reference("refs/remotes/origin/main", published, false, "fixture")
            .unwrap();
        repo.find_branch("main", BranchType::Local)
            .unwrap()
            .set_upstream(Some("origin/main"))
            .unwrap();
        let middle = commit_file(&repo, "b", "2");
        let tip = commit_file(&repo, "c", "3");

        Self { dir, middle, tip }
    }

    pub(super) fn open(&self) -> Repository {
        Repository::open(self.dir.path()).unwrap()
    }

    fn shallow_file(&self) -> PathBuf {
        self.dir.path().join(".git/shallow")
    }

    pub(super) fn make_shallow_at(&self, boundary: Oid) {
        std::fs::write(self.shallow_file(), format!("{boundary}\n")).unwrap();
    }

    pub(super) fn make_whole(&self) {
        std::fs::remove_file(self.shallow_file()).unwrap();
    }
}

pub(super) fn counts(tracking: &Tracking, memo: &AheadBehindMemo) -> (usize, usize) {
    counts_through(&mut tracking.open(), memo)
}

pub(super) fn counts_through(repo: &mut Repository, memo: &AheadBehindMemo) -> (usize, usize) {
    let main = list(repo, memo).unwrap().local.remove(0);

    (main.ahead, main.behind)
}
