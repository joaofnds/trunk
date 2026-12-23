use std::path::Path;

use trunk_lib::state::OpenRepos;

use crate::common::context::TestContext;

pub struct TestContextBuilder {
    steps: Vec<BuildStep>,
    packed: bool,
}

/// One index edit waiting for the next commit, kept in the order the caller
/// declared it.
enum PendingChange {
    Add(String),
    Remove(String),
}

enum BuildStep {
    WriteFile {
        path: String,
        content: Vec<u8>,
    },
    RemoveFile {
        path: String,
    },
    #[cfg(unix)]
    MakeExecutable {
        path: String,
    },
    Commit {
        message: String,
        secs: Option<i64>,
    },
    Branch {
        name: String,
    },
    Checkout {
        name: String,
    },
    Merge {
        branch: String,
    },
    Conflict {
        branch: String,
    },
    Tag {
        name: String,
    },
    Stash {
        message: Option<String>,
    },
    Remote {
        name: String,
    },
    Tracking {
        remote: String,
        branch: String,
    },
    Pushed {
        remote: String,
        branch: String,
    },
    RemoteCommit(RemoteCommit),
}

struct RemoteCommit {
    remote: String,
    branch: String,
    path: String,
    content: String,
    message: String,
}

impl BuildStep {
    /// Whether the step may read or move a branch, and so needs a run of
    /// commits on HEAD's branch before it runs. Only file edits and commits
    /// leave the branch alone.
    const fn needs_branch_written(&self) -> bool {
        match self {
            Self::WriteFile { .. } | Self::RemoveFile { .. } | Self::Commit { .. } => false,
            #[cfg(unix)]
            Self::MakeExecutable { .. } => false,
            _ => true,
        }
    }
}

/// 2026-01-01T00:00:00Z, the same base `scripts/qa-*-fixtures.sh` pin. Commits are spaced a
/// day apart because the graph sorts with `TOPOLOGICAL | TIME`: same-second commits sort
/// arbitrarily and can render a coincidentally-correct layout.
const FIXTURE_BASE_SECS: i64 = 1_767_225_600;
const FIXTURE_DAY_SECS: i64 = 86_400;

/// A signature pinned to `secs`, so a rebuild of one shape produces byte-identical history.
fn pinned_signature(secs: i64) -> git2::Signature<'static> {
    git2::Signature::new("Test User", "test@example.com", &git2::Time::new(secs, 0))
        .expect("build a pinned signature")
}

/// Where every step that writes a commit takes its day from. `repo.signature()` reads the wall
/// clock, under which two builds of one shape have different OIDs and the graph's
/// `TOPOLOGICAL | TIME` sort resolves by tie-break.
struct Clock {
    secs: i64,
}

impl Clock {
    const fn new() -> Self {
        Self {
            secs: FIXTURE_BASE_SECS,
        }
    }

    fn next_day(&mut self) -> git2::Signature<'static> {
        let signature = pinned_signature(self.secs);
        self.secs += FIXTURE_DAY_SECS;

        signature
    }
}

impl TestContextBuilder {
    pub const fn new() -> Self {
        Self {
            steps: Vec::new(),
            packed: false,
        }
    }

    /// Keep the objects `build` writes in memory and write them to disk as one pack at
    /// the end, instead of one loose file each.
    pub const fn packed(&mut self) -> &mut Self {
        self.packed = true;
        self
    }

    pub fn with_file(&mut self, path: &str, content: &str) -> &mut Self {
        self.with_binary_file(path, content.as_bytes())
    }

    pub fn with_binary_file(&mut self, path: &str, content: &[u8]) -> &mut Self {
        self.steps.push(BuildStep::WriteFile {
            path: path.to_string(),
            content: content.to_vec(),
        });
        self
    }

    /// A file with its executable bits set, so the next commit records it as 100755.
    #[cfg(unix)]
    pub fn with_executable_file(&mut self, path: &str, content: &str) -> &mut Self {
        self.with_file(path, content);
        self.steps.push(BuildStep::MakeExecutable {
            path: path.to_string(),
        });
        self
    }

    /// Delete a tracked file from the workdir and the index, so the next commit
    /// records the removal. Paired with `with_file` under a new name, this is how
    /// a fixture states a rename that git must detect by content similarity.
    pub fn with_removed_file(&mut self, path: &str) -> &mut Self {
        self.steps.push(BuildStep::RemoveFile {
            path: path.to_string(),
        });
        self
    }

    pub fn with_commit(&mut self, message: &str) -> &mut Self {
        self.steps.push(BuildStep::Commit {
            message: message.to_string(),
            secs: None,
        });
        self
    }

    /// A commit at the timestamp the caller names, leaving the day-spacing clock
    /// `with_commit` reads exactly where it was.
    pub fn with_commit_at(&mut self, message: &str, secs: i64) -> &mut Self {
        self.steps.push(BuildStep::Commit {
            message: message.to_string(),
            secs: Some(secs),
        });
        self
    }

    pub fn with_branch(&mut self, name: &str) -> &mut Self {
        self.steps.push(BuildStep::Branch {
            name: name.to_string(),
        });
        self
    }

    pub fn checkout(&mut self, name: &str) -> &mut Self {
        self.steps.push(BuildStep::Checkout {
            name: name.to_string(),
        });
        self
    }

    pub fn merge(&mut self, branch: &str) -> &mut Self {
        self.steps.push(BuildStep::Merge {
            branch: branch.to_string(),
        });
        self
    }

    pub fn with_conflict(&mut self, branch: &str) -> &mut Self {
        self.steps.push(BuildStep::Conflict {
            branch: branch.to_string(),
        });
        self
    }

    pub fn with_tag(&mut self, name: &str) -> &mut Self {
        self.steps.push(BuildStep::Tag {
            name: name.to_string(),
        });
        self
    }

    pub fn with_stash(&mut self, message: Option<&str>) -> &mut Self {
        self.steps.push(BuildStep::Stash {
            message: message.map(std::string::ToString::to_string),
        });
        self
    }

    pub fn with_remote(&mut self, name: &str) -> &mut Self {
        self.steps.push(BuildStep::Remote {
            name: name.to_string(),
        });
        self
    }

    /// Points `branch` at `remote`, which `with_remote` deliberately leaves
    /// unconfigured, so a bare `git pull`/`git push` has a target.
    pub fn with_tracking(&mut self, remote: &str, branch: &str) -> &mut Self {
        self.steps.push(BuildStep::Tracking {
            remote: remote.to_string(),
            branch: branch.to_string(),
        });
        self
    }

    /// Publishes `branch` to `remote` and points the tracking ref at it, standing
    /// in for the clone the repository would have come from.
    pub fn with_pushed(&mut self, remote: &str, branch: &str) -> &mut Self {
        self.steps.push(BuildStep::Pushed {
            remote: remote.to_string(),
            branch: branch.to_string(),
        });
        self
    }

    /// Commits straight into the bare remote, standing in for another clone
    /// pushing to it. `branch` must already exist there: push it first.
    pub fn with_remote_commit(
        &mut self,
        remote: &str,
        branch: &str,
        path: &str,
        content: &str,
        message: &str,
    ) -> &mut Self {
        self.steps.push(BuildStep::RemoteCommit(RemoteCommit {
            remote: remote.to_string(),
            branch: branch.to_string(),
            path: path.to_string(),
            content: content.to_string(),
            message: message.to_string(),
        }));
        self
    }

    pub fn build(&self) -> TestContext {
        let holds_conflict = self
            .steps
            .iter()
            .any(|step| matches!(step, BuildStep::Conflict { .. }));
        assert!(
            !(self.packed && holds_conflict),
            "a packed build cannot hold a conflict: its index names blobs no commit reaches"
        );

        let dir = tempfile::tempdir().expect("failed to create tempdir");
        let mut build = Build::start(dir.path());
        let memory_odb = self.packed.then(|| git2::Odb::new().unwrap());
        let mempack = memory_odb
            .as_ref()
            .map(|odb| keep_new_objects_in_memory(&build.repo, odb));

        for step in &self.steps {
            build.run(step);
        }
        let repo = build.finish();

        match mempack {
            Some(mempack) => write_as_one_pack(repo, dir.path(), &mempack),
            None => drop(repo),
        }

        let path = dir.path().display().to_string();
        let state_map = OpenRepos::from_iter([(path.clone(), dir.path().to_path_buf())]);

        TestContext::from_parts(dir, path, state_map)
    }
}

/// A repository partway through a builder's steps.
struct Build<'a> {
    repo: git2::Repository,
    root: &'a Path,
    clock: Clock,
    /// Index edits waiting for the next commit, in declaration order: a step rewriting a path
    /// the same commit removed must land as the caller wrote it, not be cancelled by a removal
    /// replayed afterwards.
    pending: Vec<PendingChange>,
    stashes: usize,
    /// The newest commit, until the branch is moved to it. Moving the branch on every commit
    /// instead rewrites its loose ref and two reflogs per commit, which holds the deep
    /// app-suite seeds past the stall alarm.
    unwritten_tip: Option<git2::Oid>,
}

impl<'a> Build<'a> {
    fn start(root: &'a Path) -> Self {
        let repo = git2::Repository::init(root).expect("failed to init repo");
        let mut cfg = repo.config().expect("failed to get config");
        cfg.set_str("user.name", "Test User").unwrap();
        cfg.set_str("user.email", "test@example.com").unwrap();
        repo.set_head("refs/heads/main").unwrap();

        Self {
            repo,
            root,
            clock: Clock::new(),
            pending: Vec::new(),
            stashes: 0,
            unwritten_tip: None,
        }
    }

    fn run(&mut self, step: &BuildStep) {
        if step.needs_branch_written() {
            self.write_unwritten_tip();
        }

        match step {
            BuildStep::WriteFile { path, content } => self.write_file(path, content),
            BuildStep::RemoveFile { path } => self.remove_file(path),
            #[cfg(unix)]
            BuildStep::MakeExecutable { path } => make_executable(&self.root.join(path)),
            BuildStep::Commit { message, secs } => self.commit(message, *secs),
            BuildStep::Branch { name } => branch(&self.repo, name),
            BuildStep::Checkout { name } => checkout(&self.repo, name),
            BuildStep::Merge { branch } => self.merge(branch),
            BuildStep::Conflict { branch } => conflict(&self.repo, branch),
            BuildStep::Tag { name } => tag(&self.repo, name),
            BuildStep::Stash { message } => self.stash(message.as_deref()),
            BuildStep::Remote { name } => remote(&self.repo, self.root, name),
            BuildStep::Tracking { remote, branch } => tracking(&self.repo, remote, branch),
            BuildStep::Pushed { remote, branch } => pushed(&self.repo, remote, branch),
            BuildStep::RemoteCommit(commit) => self.remote_commit(commit),
        }
    }

    fn finish(mut self) -> git2::Repository {
        self.write_unwritten_tip();
        self.repo.index().unwrap().write().unwrap();

        self.repo
    }

    fn write_unwritten_tip(&mut self) {
        if let Some(tip) = self.unwritten_tip.take() {
            write_branch(&self.repo, tip);
        }
    }

    /// Write a file into the working tree and queue it for the next commit.
    fn write_file(&mut self, path: &str, content: &[u8]) {
        let full_path = self.root.join(path);
        if let Some(parent) = full_path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&full_path, content).unwrap();
        self.pending.push(PendingChange::Add(path.to_string()));
    }

    /// Delete a file from the working tree and queue its removal.
    fn remove_file(&mut self, path: &str) {
        std::fs::remove_file(self.root.join(path)).unwrap();
        self.pending.push(PendingChange::Remove(path.to_string()));
    }

    /// Commit every queued change, taking the next day off the clock unless pinned.
    fn commit(&mut self, message: &str, secs: Option<i64>) {
        let sig = secs.map_or_else(|| self.clock.next_day(), pinned_signature);
        let mut index = self.repo.index().unwrap();
        for change in self.pending.drain(..) {
            match change {
                PendingChange::Add(file) => index.add_path(Path::new(&file)).unwrap(),
                PendingChange::Remove(file) => index.remove_path(Path::new(&file)).unwrap(),
            }
        }

        let parent = self.unwritten_tip.map_or_else(
            || head_commit(&self.repo),
            |tip| Some(self.repo.find_commit(tip).unwrap()),
        );
        let tip = commit_index(&self.repo, &mut index, &sig, message, parent.as_ref());

        self.unwritten_tip = Some(tip);
    }

    /// Merge a branch into HEAD, committing the result.
    fn merge(&mut self, branch: &str) {
        let sig = self.clock.next_day();
        let repo = &self.repo;
        let branch_ref = repo.find_branch(branch, git2::BranchType::Local).unwrap();
        let theirs = branch_ref.get().peel_to_commit().unwrap();
        let ours = repo.head().unwrap().peel_to_commit().unwrap();

        let base = repo.merge_base(ours.id(), theirs.id()).unwrap();
        let base = repo.find_commit(base).unwrap().tree().unwrap();
        let mut merged = repo
            .merge_trees(&base, &ours.tree().unwrap(), &theirs.tree().unwrap(), None)
            .unwrap();
        let tree = repo.find_tree(merged.write_tree_to(repo).unwrap()).unwrap();

        let message = format!("Merge branch '{branch}'");
        repo.commit(Some("HEAD"), &sig, &sig, &message, &tree, &[&ours, &theirs])
            .unwrap();
    }

    /// Stash a modification, committing a marker file the first time so there is
    /// something tracked to stash.
    fn stash(&mut self, message: Option<&str>) {
        let sig = self.clock.next_day();
        let marker = self.root.join(".stash_marker");
        if !marker.exists() {
            self.commit_stash_marker(&marker, &sig);
        }

        std::fs::write(&marker, format!("modified-{}", self.stashes)).unwrap();
        self.stashes += 1;
        self.repo
            .stash_save(&sig, message.unwrap_or("stash"), None)
            .unwrap();
    }

    fn commit_stash_marker(&self, marker: &Path, sig: &git2::Signature<'_>) {
        std::fs::write(marker, "initial").unwrap();
        let mut index = self.repo.index().unwrap();
        index.add_path(Path::new(".stash_marker")).unwrap();
        index.write().unwrap();

        let parent = head_commit(&self.repo);
        let commit = commit_index(
            &self.repo,
            &mut index,
            sig,
            "Add stash marker",
            parent.as_ref(),
        );
        write_branch(&self.repo, commit);
    }

    /// Commit directly into the bare remote, so the local branch falls behind.
    fn remote_commit(&mut self, commit: &RemoteCommit) {
        let sig = self.clock.next_day();
        let bare =
            git2::Repository::open(self.root.join(format!("{}.git", commit.remote))).unwrap();
        let refname = format!("refs/heads/{}", commit.branch);
        let tip = bare
            .find_reference(&refname)
            .unwrap()
            .peel_to_commit()
            .unwrap();

        let blob = bare.blob(commit.content.as_bytes()).unwrap();
        let mut tree = bare.treebuilder(Some(&tip.tree().unwrap())).unwrap();
        tree.insert(&commit.path, blob, git2::FileMode::Blob.into())
            .unwrap();
        let tree = bare.find_tree(tree.write().unwrap()).unwrap();

        bare.commit(Some(&refname), &sig, &sig, &commit.message, &tree, &[&tip])
            .unwrap();
    }
}

/// Point the repository at an object database whose only backend is in memory.
fn keep_new_objects_in_memory<'odb>(
    repo: &git2::Repository,
    odb: &'odb git2::Odb<'static>,
) -> git2::Mempack<'odb> {
    let mempack = odb.add_new_mempack_backend(3).unwrap();
    repo.set_odb(odb).unwrap();
    mempack
}

/// Write every object a commit reaches from memory to the repository's disk as one pack.
fn write_as_one_pack(repo: git2::Repository, root: &Path, mempack: &git2::Mempack<'_>) {
    use std::io::Write;

    let mut pack = git2::Buf::new();
    mempack.dump(&repo, &mut pack).unwrap();
    drop(repo);

    let on_disk = git2::Repository::open(root).unwrap();
    let odb = on_disk.odb().unwrap();
    let mut writer = odb.packwriter().unwrap();
    writer.write_all(&pack).unwrap();
    writer.commit().unwrap();
}

/// Set a file's executable bits, which `add_path` then records as mode 100755.
#[cfg(unix)]
pub fn make_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt as _;

    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// The commit HEAD names, or none while its branch is unborn.
fn head_commit(repo: &git2::Repository) -> Option<git2::Commit<'_>> {
    match repo.head() {
        Ok(head) => Some(head.peel_to_commit().unwrap()),
        Err(error) if error.code() == git2::ErrorCode::UnbornBranch => None,
        Err(error) => panic!("HEAD is unreadable: {error}"),
    }
}

/// Commit the index's tree onto `parent` without moving any ref.
fn commit_index(
    repo: &git2::Repository,
    index: &mut git2::Index,
    sig: &git2::Signature<'_>,
    message: &str,
    parent: Option<&git2::Commit<'_>>,
) -> git2::Oid {
    let tree_oid = index.write_tree().unwrap();
    let tree = repo.find_tree(tree_oid).unwrap();
    let parents: Vec<&git2::Commit> = parent.into_iter().collect();

    repo.commit(None, sig, sig, message, &tree, &parents)
        .unwrap()
}

/// Move HEAD's branch to `tip`, logging each commit since its old tip in HEAD's reflog as
/// `git commit` does, since Undo reads that log to tell a commit from a checkout.
fn write_branch(repo: &git2::Repository, tip: git2::Oid) {
    let head = repo.find_reference("HEAD").unwrap();
    let branch = head
        .symbolic_target()
        .unwrap()
        .expect("the builder never detaches HEAD")
        .to_owned();
    let old_tip = repo.refname_to_id(&branch).ok();

    repo.reference(&branch, tip, true, "commit").unwrap();
    log_commits_on_head(repo, old_tip, tip);
}

fn log_commits_on_head(repo: &git2::Repository, old_tip: Option<git2::Oid>, tip: git2::Oid) {
    let mut made = Vec::new();
    let mut next = Some(repo.find_commit(tip).unwrap());
    while let Some(commit) = next.filter(|commit| Some(commit.id()) != old_tip) {
        next = commit.parents().next();
        made.push(commit);
    }

    let mut reflog = repo.reflog("HEAD").unwrap();
    let batched = reflog.get(0).unwrap();
    assert_eq!(
        batched.id_new(),
        tip,
        "the branch move was not logged on HEAD"
    );
    reflog.remove(0, false).unwrap();
    for commit in made.iter().rev() {
        let kind = if commit.parent_count() == 0 {
            "commit (initial)"
        } else {
            "commit"
        };
        let message = format!("{kind}: {}", commit.summary().ok().flatten().unwrap_or(""));
        reflog
            .append(commit.id(), &commit.committer(), Some(&message))
            .unwrap();
    }
    reflog.write().unwrap();
}

/// Branch at the current HEAD.
fn branch(repo: &git2::Repository, name: &str) {
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    repo.branch(name, &head, false).unwrap();
}

/// Point HEAD at a branch and force the working tree to match.
fn checkout(repo: &git2::Repository, name: &str) {
    repo.set_head(&format!("refs/heads/{name}")).unwrap();
    repo.checkout_head(Some(git2::build::CheckoutBuilder::default().force()))
        .unwrap();
}

/// Start a merge and leave the repository in its conflicted state.
fn conflict(repo: &git2::Repository, branch: &str) {
    let branch_ref = repo.find_branch(branch, git2::BranchType::Local).unwrap();
    let their_commit = branch_ref.get().peel_to_commit().unwrap();
    let annotated = repo.find_annotated_commit(their_commit.id()).unwrap();

    repo.merge(&[&annotated], None, None).unwrap();
    // Leave the repo in merge/conflict state -- do NOT commit
}

/// Tag the current HEAD.
fn tag(repo: &git2::Repository, name: &str) {
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    let obj = head.as_object();
    repo.tag_lightweight(name, obj, false).unwrap();
}

/// Add a bare repository alongside the working one and register it as a remote.
fn remote(repo: &git2::Repository, root: &Path, name: &str) {
    // Create a bare repo as the remote
    let bare_path = root.join(format!("{name}.git"));
    git2::Repository::init_bare(&bare_path).unwrap();

    let bare_url = bare_path.display().to_string();
    repo.remote(name, &bare_url).unwrap();
}

/// Configure a branch's upstream.
fn tracking(repo: &git2::Repository, remote: &str, branch: &str) {
    let mut cfg = repo.config().unwrap();
    cfg.set_str(&format!("branch.{branch}.remote"), remote)
        .unwrap();
    cfg.set_str(
        &format!("branch.{branch}.merge"),
        &format!("refs/heads/{branch}"),
    )
    .unwrap();
}

/// Push a branch to its remote and seed the tracking ref.
fn pushed(repo: &git2::Repository, remote: &str, branch: &str) {
    let mut handle = repo.find_remote(remote).unwrap();
    handle
        .push(&[format!("refs/heads/{branch}:refs/heads/{branch}")], None)
        .unwrap();

    let tip = repo
        .find_reference(&format!("refs/heads/{branch}"))
        .unwrap()
        .peel_to_commit()
        .unwrap();

    // Written here rather than left to the push: over the local transport
    // libgit2 need not update the tip, and without it the branch has no
    // upstream to be ahead of.
    repo.reference(
        &format!("refs/remotes/{remote}/{branch}"),
        tip.id(),
        true,
        "seed the tracking ref",
    )
    .unwrap();
}
