use std::path::PathBuf;

use git2::{Oid, Repository};

use crate::background_fetch::fixtures::harness::Harness;
use crate::background_fetch::fixtures::remotes::RemoteFixture;

const PRIVATE_REF: &str = "refs/worktree/from-origin";

pub(super) struct Worktrees {
    pub(super) clone: RemoteFixture,
    pub(super) linked: PathBuf,
    _directory: tempfile::TempDir,
}

impl Worktrees {
    pub(super) fn new() -> Self {
        let clone = RemoteFixture::new();
        let directory = tempfile::tempdir().unwrap();
        let linked = directory.path().join("linked");
        let repo = clone.clone();
        let topic = repo
            .reference("refs/heads/topic", clone.existing, false, "fixture")
            .unwrap();
        repo.worktree(
            "linked",
            &linked,
            Some(git2::WorktreeAddOptions::new().reference(Some(&topic))),
        )
        .unwrap();

        Self {
            clone,
            linked,
            _directory: directory,
        }
    }

    pub(super) fn opened(&self) -> Harness {
        let mut harness = Harness::setup();
        harness.open(self.clone.clone.path());
        harness.open(&self.linked);

        harness
    }

    pub(super) fn linked(&self) -> Repository {
        Repository::open(&self.linked).unwrap()
    }
}

pub(super) fn worktrees_with_a_private_ref() -> Worktrees {
    let worktrees = Worktrees::new();
    worktrees
        .clone
        .clone()
        .config()
        .unwrap()
        .set_str(
            "remote.origin.fetch",
            &format!("+refs/heads/main:{PRIVATE_REF}"),
        )
        .unwrap();

    worktrees
}

pub(super) fn private_ref(repo: &Repository) -> Option<Oid> {
    repo.refname_to_id(PRIVATE_REF).ok()
}
