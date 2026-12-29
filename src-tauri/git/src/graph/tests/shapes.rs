//! `fidelity.rs` captures each shape into `graph-corpus/rule-inputs/`, which the
//! named-rule tests read.
//!
//! A test builds a shape itself only where its subject is git2, since a capture would
//! record the answer rather than test it.
//!
//! Every shape pins its timestamps, because same-second commits sort arbitrarily, and two
//! builds of an unpinned shape give different OIDs the fidelity check cannot compare.

pub(super) mod backdated_stashes;
pub(super) mod continuations;
pub(super) mod merges;
pub(super) mod stashes;

use git2::{Oid, Repository};
use tempfile::TempDir;

use crate::test_repo::{commit_tree, stage};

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

pub(super) struct History {
    dir: TempDir,
    pub(super) repo: Repository,
}

impl History {
    pub(super) fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let repo = Repository::init(dir.path()).unwrap();
        let mut config = repo.config().unwrap();
        config.set_str("user.name", "T").unwrap();
        config.set_str("user.email", "t@t.com").unwrap();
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
        stage(&self.repo, &[(file, content)]);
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
        let mut config = self.repo.config().unwrap();

        config
            .set_str("remote.origin.url", "file:///nonexistent")
            .unwrap();
        config
            .set_str("remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*")
            .unwrap();
        config.set_str("branch.main.remote", "origin").unwrap();
        config.set_str("branch.main.merge", MAIN).unwrap();
    }

    pub(super) fn finish(self) -> Shape {
        drop(self.repo);

        opened(self.dir)
    }
}

pub(super) struct Branch<'a> {
    pub(super) repo: &'a Repository,
    pub(super) refname: &'a str,
}

impl Branch<'_> {
    pub(super) fn commit(
        &self,
        secs: i64,
        summary: &str,
        (file, content): (&str, &str),
        parents: &[Oid],
    ) -> Oid {
        stage(self.repo, &[(file, content)]);
        let tree = self.repo.index().unwrap().write_tree().unwrap();
        let commit = commit_tree(self.repo, tree, parents, &sig_at(secs), summary);
        self.repo
            .reference(self.refname, commit, true, "commit")
            .unwrap();

        commit
    }
}
