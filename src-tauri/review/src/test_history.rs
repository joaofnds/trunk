use git2::{Oid, Repository};
use tempfile::TempDir;
use trunk_git::test_repo::{by, commit_beside};

pub(crate) struct TestHistory {
    pub repo: Repository,
    pub root: Oid,
    pub fork: Oid,
    pub middle: Oid,
    pub main: Oid,
    pub side: Oid,
    pub merged: Oid,
    _dir: TempDir,
}

impl TestHistory {
    pub(crate) fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let repo = Repository::init(dir.path()).unwrap();
        let root = commit(&repo, "root", &[]);
        let fork = commit(&repo, "fork", &[root]);
        let middle = commit(&repo, "middle", &[fork]);
        let main = commit(&repo, "main", &[middle]);
        let side = commit(&repo, "side", &[fork]);
        let merged = commit(&repo, "merged", &[main, side]);

        Self {
            repo,
            root,
            fork,
            middle,
            main,
            side,
            merged,
            _dir: dir,
        }
    }

    pub(crate) fn commit(&self, summary: &str, parents: &[Oid]) -> Oid {
        commit(&self.repo, summary, parents)
    }
}

pub(crate) fn missing_commit() -> Oid {
    Oid::from_bytes(&[1; 20]).unwrap()
}

fn commit(repo: &Repository, summary: &str, parents: &[Oid]) -> Oid {
    commit_beside(repo, parents, &[], &by("Mia", 100), summary)
}
