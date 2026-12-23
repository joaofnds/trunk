mod http_remote;

pub use http_remote::{Gate, HttpRemote};

use crate::error::{Code, TrunkError};
use crate::fetch::{FetchOutcome, FetchRequest, append_fetch_head, execute_repository};
use git2::{Config, Oid, Repository, Signature, Time, WorktreeAddOptions};
use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;

/// A repository whose `origin` holds `main` and the tag `v1`, both at `first`.
pub struct FetchFixture {
    pub directory: TempDir,
    pub remote: Repository,
    pub local: Repository,
    pub first: Oid,
}

impl FetchFixture {
    pub fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let remote = bare_repository(directory.path().join("remote.git"));
        let first = commit_to_main(&remote, "first");
        let local = Repository::init(directory.path().join("local")).unwrap();
        isolate(&local);
        let fixture = Self {
            directory,
            remote,
            local,
            first,
        };
        fixture.set_remote_ref("refs/tags/v1", first);
        fixture.configure("remote.origin.proxy", "");
        fixture.add_remote("origin", &fixture.remote);

        fixture
    }

    /// `new`, with everything the remote holds already fetched.
    pub fn fetched() -> Self {
        let fixture = Self::new();
        fixture.fetch().unwrap();

        fixture
    }

    pub fn request(&self) -> FetchRequest {
        request_in(&self.local)
    }

    pub fn fetch(&self) -> Result<(), TrunkError> {
        fetch(&self.request())
    }

    /// Why the fetch failed.
    pub fn refusal(&self) -> Code {
        refusal(&self.request())
    }

    pub fn outcome(&self) -> FetchOutcome {
        outcome(&self.request())
    }

    pub fn add_remote(&self, name: &str, remote: &Repository) {
        let path = remote.path().to_str().unwrap();

        self.local.remote(name, path).unwrap();
    }

    /// Puts `origin` at `url`.
    pub fn move_remote_to(&self, url: &str) {
        self.local.remote_set_url("origin", url).unwrap();
    }

    /// Puts a commit on top of the remote's `main`.
    pub fn advance(&self) -> Oid {
        commit_to_main(&self.remote, "next")
    }

    pub fn set_remote_ref(&self, name: &str, commit: Oid) {
        self.remote.reference(name, commit, true, "moved").unwrap();
    }

    pub fn delete_remote_ref(&self, name: &str) {
        self.remote.find_reference(name).unwrap().delete().unwrap();
    }

    pub fn set_local_ref(&self, name: &str, commit: Oid) {
        self.local.reference(name, commit, true, "moved").unwrap();
    }

    pub fn local_ref(&self, name: &str) -> Option<Oid> {
        self.local.refname_to_id(name).ok()
    }

    /// Where the last fetch left the remote's `main`.
    pub fn fetched_main(&self) -> Option<Oid> {
        self.local_ref("refs/remotes/origin/main")
    }

    pub fn configure(&self, key: &str, value: &str) {
        self.local.config().unwrap().set_str(key, value).unwrap();
    }

    /// Fetches `refspec` alone from `origin`.
    pub fn fetch_only(&self, refspec: &str) {
        self.configure("remote.origin.fetch", refspec);
    }

    pub fn also_fetch(&self, refspec: &str) {
        self.local.remote_add_fetch("origin", refspec).unwrap();
    }

    pub fn make_shallow(&self) {
        fs::write(
            self.local.path().join("shallow"),
            format!("{}\n", self.first),
        )
        .unwrap();
    }

    /// The `FETCH_HEAD` file, empty where there is none.
    pub fn metadata(&self) -> String {
        metadata_of(&self.local)
    }

    /// A worktree with a new branch of its name checked out.
    pub fn linked(&self, branch: &str) -> Repository {
        self.set_local_ref(&format!("refs/heads/{branch}"), self.first);
        let reference = self
            .local
            .find_reference(&format!("refs/heads/{branch}"))
            .unwrap();
        let mut options = WorktreeAddOptions::new();
        options.reference(Some(&reference));
        let worktree = self
            .local
            .worktree(branch, &self.directory.path().join(branch), Some(&options))
            .unwrap();

        Repository::open_from_worktree(&worktree).unwrap()
    }

    /// Configures a credential helper that would sign in to any remote.
    pub fn credential_helper(&self) -> CredentialHelper {
        let input = self.directory.path().join("helper-input");
        let path = input.to_str().unwrap().replace('\'', "'\\''");
        self.configure(
            "credential.helper",
            &format!("!cat > '{path}'; printf 'username=fetcher\\npassword=secret\\n'"),
        );

        CredentialHelper { input }
    }
}

pub struct CredentialHelper {
    /// Where the helper writes what it is asked.
    input: PathBuf,
}

impl CredentialHelper {
    pub fn was_asked(&self) -> bool {
        self.input.exists()
    }
}

pub fn bare_repository(path: PathBuf) -> Repository {
    let repo = Repository::init_bare(path).unwrap();
    isolate(&repo);
    repo.set_head("refs/heads/main").unwrap();

    repo
}

pub fn commit_to_main(repo: &Repository, message: &str) -> Oid {
    let signature = Signature::new("Fetcher", "fetcher@example.com", &Time::new(0, 0)).unwrap();
    let empty = repo.treebuilder(None).unwrap().write().unwrap();
    let tree = repo.find_tree(empty).unwrap();
    let parent = repo
        .refname_to_id("refs/heads/main")
        .and_then(|tip| repo.find_commit(tip))
        .ok();

    repo.commit(
        Some("refs/heads/main"),
        &signature,
        &signature,
        message,
        &tree,
        parent.iter().collect::<Vec<_>>().as_slice(),
    )
    .unwrap()
}

pub fn request_in(repo: &Repository) -> FetchRequest {
    FetchRequest {
        path: repo.workdir().unwrap().to_string_lossy().into_owned(),
        remote: "origin".into(),
        append_fetch_head: false,
    }
}

pub fn fetch(request: &FetchRequest) -> Result<(), TrunkError> {
    outcome(request).result
}

pub fn refusal(request: &FetchRequest) -> Code {
    fetch(request).expect_err("the fetch is refused").code
}

pub fn outcome(request: &FetchRequest) -> FetchOutcome {
    let repo = Repository::open(&request.path).unwrap();
    isolate(&repo);

    execute_repository(&repo, request, append_fetch_head).unwrap_or_else(|error| FetchOutcome {
        result: Err(error),
        metadata_written: false,
    })
}

pub fn metadata_of(repo: &Repository) -> String {
    fs::read_to_string(repo.path().join("FETCH_HEAD")).unwrap_or_default()
}

/// Reads the repository's own configuration alone, since the machine's may set a policy.
fn isolate(repo: &Repository) {
    let own = Config::open(&repo.commondir().join("config")).unwrap();

    repo.set_config(&own).unwrap();
}
