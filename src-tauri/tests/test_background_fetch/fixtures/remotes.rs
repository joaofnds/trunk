use git2::{Oid, Repository};
use serde_json::Value;
use std::path::PathBuf;

use crate::common::context::TestContext;
use crate::common::graph_shapes::{raw_commit, sig_at};

pub struct RemoteFixture {
    pub source: TestContext,
    pub remote: tempfile::TempDir,
    pub clone: tempfile::TempDir,
    pub root: Oid,
    pub existing: Oid,
}

impl RemoteFixture {
    pub fn new() -> Self {
        let source = TestContext::builder()
            .with_file("README.md", "root")
            .with_commit_at("Root", 1_700_000_000)
            .with_file("existing.txt", "existing")
            .with_commit_at("Existing object", 1_700_086_400)
            .build();
        let repo = source.repo();
        let existing = repo.head().unwrap().target().unwrap();
        let root = repo.find_commit(existing).unwrap().parent_id(0).unwrap();
        repo.reference("refs/heads/other", existing, true, "fixture")
            .unwrap();
        let remote = tempfile::tempdir().unwrap();
        let bare = Repository::init_bare(remote.path()).unwrap();
        bare.set_head("refs/heads/main").unwrap();
        repo.remote_anonymous(remote.path().to_str().unwrap())
            .unwrap()
            .push(
                &[
                    "refs/heads/main:refs/heads/main",
                    "refs/heads/other:refs/heads/other",
                ],
                None,
            )
            .unwrap();
        bare.reference("refs/heads/main", root, true, "fixture")
            .unwrap();
        let clone = tempfile::tempdir().unwrap();
        Repository::clone(remote.path().to_str().unwrap(), clone.path()).unwrap();
        Self {
            source,
            remote,
            clone,
            root,
            existing,
        }
    }

    /// A clone with a second remote, which a `BlockedFetch` never hears back from.
    pub fn with_a_blocked_remote() -> Self {
        let fixture = Self::new();
        fixture.add_remote("blocked");
        fixture
    }

    /// Give the clone another remote at the same address as its origin.
    pub fn add_remote(&self, name: &str) {
        self.clone().remote(name, self.address()).unwrap();
    }

    /// Give the clone a remote whose address holds no repository.
    pub fn add_missing_remote(&self, name: &str) {
        self.clone().remote(name, &self.missing_address()).unwrap();
    }

    pub fn address(&self) -> &str {
        self.remote.path().to_str().unwrap()
    }

    pub fn missing_address(&self) -> String {
        format!("{}/missing.git", self.address())
    }

    pub fn path(&self) -> &str {
        self.clone.path().to_str().unwrap()
    }

    pub fn fetch_head(&self) -> PathBuf {
        self.clone().path().join("FETCH_HEAD")
    }

    /// The commit the clone last saw on origin's main branch.
    pub fn seen_main(&self) -> Option<Oid> {
        self.clone()
            .find_reference("refs/remotes/origin/main")
            .unwrap()
            .target()
    }

    pub fn remote(&self) -> Repository {
        Repository::open_bare(self.remote.path()).unwrap()
    }

    pub fn clone(&self) -> Repository {
        Repository::open(self.clone.path()).unwrap()
    }

    pub fn advance_main(&self) -> Oid {
        let repo = self.source.repo();
        let parent = repo.find_commit(self.existing).unwrap();
        let oid = raw_commit(
            &repo,
            &sig_at(1_700_172_800),
            "refs/heads/main",
            "Remote update",
            "new.txt",
            "new",
            &[&parent],
        );
        repo.remote_anonymous(self.address())
            .unwrap()
            .push(&["refs/heads/main:refs/heads/main"], None)
            .unwrap();
        oid
    }
}

pub fn remote_outcome<'a>(report: &'a Value, remote: &str) -> &'a Value {
    report["remotes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|outcome| outcome["remote"] == remote)
        .unwrap()
}
