use std::path::PathBuf;

use git2::{Oid, Repository};
use serde_json::Value;
use trunk_git::test_repo::{by, commit_files_as, head_commit};
use trunk_lib::repo_path::RepoPath;

use crate::common::context::TestContext;

const BLOCKED_UPLOAD_PACK: &str = "remote.blocked.uploadpack";

pub(crate) struct RemoteFixture {
    pub source: TestContext,
    pub remote: tempfile::TempDir,
    pub clone: tempfile::TempDir,
    pub root: Oid,
    pub existing: Oid,
}

impl RemoteFixture {
    pub(crate) fn new() -> Self {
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

    pub(crate) fn with_a_blocked_remote() -> Self {
        let fixture = Self::new();
        fixture.add_remote("blocked");

        fixture
    }

    pub(crate) fn add_remote(&self, name: &str) {
        self.clone().remote(name, self.address()).unwrap();
    }

    pub(crate) fn add_missing_remote(&self, name: &str) {
        self.clone().remote(name, &self.missing_address()).unwrap();
    }

    pub(crate) fn reach_blocked_through(&self, upload_pack: &str) {
        let mut config = self.clone().config().unwrap();
        config.set_str(BLOCKED_UPLOAD_PACK, upload_pack).unwrap();
    }

    pub(crate) fn reach_blocked_directly(&self) {
        let mut config = self.clone().config().unwrap();
        config.remove(BLOCKED_UPLOAD_PACK).unwrap();
    }

    pub(crate) fn set(&self, name: &str, value: &str) {
        let mut config = self.clone().config().unwrap();
        config.set_str(name, value).unwrap();
    }

    pub(crate) fn also_fetch(&self, refspec: &str) {
        self.clone().remote_add_fetch("origin", refspec).unwrap();
    }

    pub(crate) fn move_origin_to(&self, url: &str) {
        self.clone().remote_set_url("origin", url).unwrap();
    }

    /// Has the clone ask `helper` alone, or nothing when it is empty, since an empty
    /// helper drops the ones the machine's own configuration names.
    pub(crate) fn sign_in_with(&self, helper: &str) {
        let mut config = self.clone().config().unwrap();
        config.set_str("credential.helper", "").unwrap();
        config
            .set_multivar("credential.helper", "^none yet$", helper)
            .unwrap();
    }

    pub(crate) fn address(&self) -> &str {
        self.remote.path().to_str().unwrap()
    }

    pub(crate) fn missing_address(&self) -> String {
        format!("{}/missing.git", self.address())
    }

    pub(crate) fn path(&self) -> RepoPath {
        self.clone.path().to_str().unwrap().into()
    }

    pub(crate) fn fetch_head(&self) -> PathBuf {
        self.clone().path().join("FETCH_HEAD")
    }

    pub(crate) fn seen_main(&self) -> Option<Oid> {
        self.clone()
            .find_reference("refs/remotes/origin/main")
            .unwrap()
            .target()
    }

    pub(crate) fn remote(&self) -> Repository {
        Repository::open_bare(self.remote.path()).unwrap()
    }

    pub(crate) fn clone(&self) -> Repository {
        Repository::open(self.clone.path()).unwrap()
    }

    pub(crate) fn advance_main(&self) -> Oid {
        let repo = self.source.repo();
        commit_files_as(
            &repo,
            &[("new.txt", Some("new"))],
            &by("T", 1_700_172_800),
            "Remote update",
        );
        repo.remote_anonymous(self.address())
            .unwrap()
            .push(&["refs/heads/main:refs/heads/main"], None)
            .unwrap();

        head_commit(&repo)
    }

    pub(crate) fn move_other_to_main(&self) {
        let remote = self.remote();
        let main = remote.refname_to_id("refs/heads/main").unwrap();
        remote
            .reference("refs/heads/other", main, true, "fixture")
            .unwrap();
    }

    pub(crate) fn locked_branches(&self) -> Vec<String> {
        let branches = self.clone().path().join("refs/remotes/origin");
        std::fs::read_dir(branches)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter_map(|name| name.strip_suffix(".lock").map(str::to_owned))
            .collect()
    }
}

pub(crate) fn remote_outcome<'a>(report: &'a Value, remote: &str) -> &'a Value {
    report["remotes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|outcome| outcome["remote"] == remote)
        .unwrap()
}
