//! The repository shapes the commit-graph tests are built from.
//!
//! Shared by two readers. `fidelity.rs` builds each one and captures it into
//! `graph-corpus/rule-inputs/`, which the named-rule tests then read instead of building a
//! repository. The tests still build the ones whose subject is git2 itself, a bare
//! repository, a corrupted object store, a `statuses()` reading, where a capture would
//! record the answer rather than test it.
//!
//! Every shape pins its timestamps. The graph sorts with `TOPOLOGICAL | TIME`, so same-second
//! commits sort arbitrarily; an unpinned shape also cannot be captured, because two builds of
//! it produce different OIDs and the fidelity check has nothing stable to compare.

pub(super) mod backdated_stashes;
pub(super) mod continuations;
pub(super) mod merges;
pub(super) mod stashes;

use std::path::Path;

use git2::{Oid, Repository};
use tempfile::TempDir;

/// A repository, and the directory it is removed with.
pub(super) type Shape = (TempDir, Repository);

pub(super) const MAIN: &str = "refs/heads/main";
pub(super) const TOPIC: &str = "refs/heads/topic";
pub(super) const UPSTREAM: &str = "refs/remotes/origin/main";

pub(super) fn sig_at(secs: i64) -> git2::Signature<'static> {
    git2::Signature::new("T", "t@t.com", &git2::Time::new(secs, 0)).expect("build a signature")
}

/// The repository in `directory`, read from disk with nothing cached from writing it.
pub(super) fn opened(directory: TempDir) -> Shape {
    let repo = Repository::open(directory.path()).unwrap();

    (directory, repo)
}

/// A repository written one commit at a time, with HEAD on `main` from the start.
pub(super) struct History {
    dir: TempDir,
    pub(super) repo: Repository,
}

impl History {
    pub(super) fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let repo = Repository::init(dir.path()).unwrap();
        let mut cfg = repo.config().unwrap();
        cfg.set_str("user.name", "T").unwrap();
        cfg.set_str("user.email", "t@t.com").unwrap();
        repo.set_head(MAIN).unwrap();

        Self { dir, repo }
    }

    pub(super) const fn on<'a>(&'a self, refname: &'a str) -> Branch<'a> {
        Branch {
            repo: &self.repo,
            refname,
        }
    }

    pub(super) fn write(&self, file: &str, content: &str) {
        std::fs::write(self.dir.path().join(file), content).unwrap();
    }

    pub(super) fn stage(&self, file: &str, content: &str) {
        stage(&self.repo, file, content);
    }

    pub(super) fn stash(&mut self, secs: i64, message: &str) -> Oid {
        self.repo.stash_save(&sig_at(secs), message, None).unwrap()
    }

    pub(super) fn checkout_main(&self) {
        self.repo.set_head(MAIN).unwrap();
        self.checkout_head();
    }

    pub(super) fn checkout_detached(&self, commit: Oid) {
        self.repo.set_head_detached(commit).unwrap();
        self.checkout_head();
    }

    pub(super) fn reset_hard(&self, commit: Oid) {
        let commit = self.repo.find_object(commit, None).unwrap();
        self.repo
            .reset(&commit, git2::ResetType::Hard, None)
            .unwrap();
    }

    fn checkout_head(&self) {
        self.repo
            .checkout_head(Some(git2::build::CheckoutBuilder::new().force()))
            .unwrap();
    }

    pub(super) fn track_origin_main(&self) {
        let mut cfg = self.repo.config().unwrap();
        cfg.set_str("remote.origin.url", "file:///nonexistent")
            .unwrap();
        cfg.set_str("remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*")
            .unwrap();
        cfg.set_str("branch.main.remote", "origin").unwrap();
        cfg.set_str("branch.main.merge", MAIN).unwrap();
    }

    pub(super) fn finish(self) -> Shape {
        drop(self.repo);

        opened(self.dir)
    }
}

/// The ref a commit lands on, which need not be the one HEAD names.
pub(super) struct Branch<'a> {
    pub(super) repo: &'a Repository,
    pub(super) refname: &'a str,
}

impl Branch<'_> {
    /// Commit everything in the index with `file` added to it.
    pub(super) fn commit(
        &self,
        secs: i64,
        summary: &str,
        (file, content): (&str, &str),
        parents: &[Oid],
    ) -> Oid {
        let tree = stage(self.repo, file, content).write_tree().unwrap();
        let tree = self.repo.find_tree(tree).unwrap();
        let sig = sig_at(secs);
        let parents: Vec<_> = parents
            .iter()
            .map(|parent| self.repo.find_commit(*parent).unwrap())
            .collect();

        self.repo
            .commit(
                Some(self.refname),
                &sig,
                &sig,
                summary,
                &tree,
                &parents.iter().collect::<Vec<_>>(),
            )
            .unwrap()
    }
}

fn stage(repo: &Repository, file: &str, content: &str) -> git2::Index {
    std::fs::write(repo.workdir().unwrap().join(file), content).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new(file)).unwrap();
    index.write().unwrap();

    index
}
