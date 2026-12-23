//! The verbs the case modules are written in: one repository, driven imperatively.
//!
//! Each writes the same bytes the git binary wrote for the shell corpus.

use std::path::{Path, PathBuf};

use git2::{Commit, Oid, Repository, RepositoryInitOptions};

mod identity;
mod merge;
mod one_pack;
mod refs;
mod remotes;
mod stash;

pub use identity::{Identity, Signature};
pub use merge::MergeDidNotConflict;
pub use remotes::{clone_bare, init_bare};

const GITLINK_MODE: u32 = 0o160_000;

pub struct Repo {
    repo: Repository,
    workdir: PathBuf,
}

impl Repo {
    /// `git init -q -b <initial_branch>` plus the identity in the repository config.
    #[must_use]
    pub fn init(path: &Path, initial_branch: &str, identity: Identity) -> Self {
        let mut options = RepositoryInitOptions::new();
        options.initial_head(initial_branch);
        let repo = Repository::init_opts(path, &options).expect("init the repository");
        let workdir = repo
            .workdir()
            .expect("an initialised repository has a workdir")
            .components()
            .collect::<PathBuf>();
        let mut this = Self { repo, workdir };
        this.config("user.name", identity.name);
        this.config("user.email", identity.email);

        this
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.workdir
    }

    /// `git config <key> <value>` in the repository's own config.
    pub fn config(&mut self, key: &str, value: &str) {
        self.repo
            .config()
            .expect("open the repository config")
            .set_str(key, value)
            .expect("write the repository config");
    }

    /// Write exactly `content` at `rel`, creating parent directories. The shell's
    /// `fixture_write` and `echo` appended one newline; `printf '%s'` did not. The case
    /// module carries whichever newline the script produced.
    pub fn write(&mut self, rel: &str, content: &str) {
        self.write_bytes(rel, content.as_bytes());
    }

    pub fn write_bytes(&mut self, rel: &str, content: &[u8]) {
        let path = self.workdir.join(rel);
        std::fs::create_dir_all(path.parent().expect("a file path has a parent"))
            .expect("create the parent directories");
        std::fs::write(path, content).expect("write the file");
    }

    /// `git add -A`: honours `.gitignore`, stages deletions.
    pub fn add_all(&mut self) {
        let mut index = self.index();
        index
            .add_all(["*"], git2::IndexAddOption::DEFAULT, None)
            .expect("stage every change");
        index.write().expect("write the index");
    }

    /// `git add -- <rels>`.
    pub fn add(&mut self, rels: &[&str]) {
        let mut index = self.index();
        for rel in rels {
            index.add_path(Path::new(rel)).expect("stage the path");
        }
        index.write().expect("write the index");
    }

    /// `git commit -qm <msg>` at a pinned date. The message gets the trailing newline git
    /// stores; the caller never adds one.
    pub fn commit(&mut self, sig: Signature, msg: &str) -> Oid {
        self.commit_split(sig, sig, msg)
    }

    /// A commit whose author and committer dates differ.
    pub fn commit_split(&mut self, author: Signature, committer: Signature, msg: &str) -> Oid {
        let tree_oid = self.index().write_tree().expect("write the index tree");
        let tree = self
            .repo
            .find_tree(tree_oid)
            .expect("find the written tree");
        let parent = self.head_commit();
        let parents: Vec<&Commit> = parent.iter().collect();

        self.repo
            .commit(
                Some("HEAD"),
                &author.to_git2(),
                &committer.to_git2(),
                &format!("{msg}\n"),
                &tree,
                &parents,
            )
            .expect("write the commit")
    }

    /// `git update-index --add --cacheinfo 160000,<oid>,<rel>`: a submodule pointer in the
    /// index. The object need not exist anywhere.
    pub fn gitlink(&mut self, rel: &str, oid: &str) {
        let mut index = self.index();
        let id = Oid::from_str(oid).expect("a gitlink target is a hex OID");
        index
            .add(&index_entry(GITLINK_MODE, id, 0, rel))
            .expect("stage the gitlink");
        index.write().expect("write the index");
    }

    /// `git rm -q -- <rel>`: git refuses a path it does not track, and so does this.
    pub fn rm(&mut self, rel: &str) {
        let mut index = self.index();
        assert!(
            index.get_path(Path::new(rel), 0).is_some(),
            "rm {rel}: not a tracked path"
        );
        let path = self.workdir.join(rel);
        std::fs::remove_file(&path).expect("remove the file");
        self.remove_emptied_directories(&path);
        index
            .remove_path(Path::new(rel))
            .expect("unstage the removed file");
        index.write().expect("write the index");
    }

    /// `git mv <from> <to>`: git refuses a source it does not track, and so does this.
    pub fn mv(&mut self, from: &str, to: &str) {
        let mut index = self.index();
        assert!(
            index.get_path(Path::new(from), 0).is_some(),
            "mv {from}: not a tracked path"
        );
        let source = self.workdir.join(from);
        let target = self.workdir.join(to);
        std::fs::create_dir_all(target.parent().expect("a file path has a parent"))
            .expect("create the target's parent directories");
        std::fs::rename(&source, target).expect("move the file");
        self.remove_emptied_directories(&source);
        index
            .remove_path(Path::new(from))
            .expect("unstage the old path");
        index.add_path(Path::new(to)).expect("stage the new path");
        index.write().expect("write the index");
    }

    /// `git clean -d`'s share of `git stash -u`: a directory left empty by a stashed file
    /// goes too, up to the worktree root.
    fn remove_emptied_directories(&self, path: &Path) {
        let mut dir = path.parent();
        while let Some(current) = dir {
            if current == self.workdir || std::fs::remove_dir(current).is_err() {
                break;
            }
            dir = current.parent();
        }
    }

    /// The index, re-read from disk every time.
    ///
    /// libgit2 caches the index and reloads it only when the file's mtime or size
    /// changed. A case that stages and commits in a tight loop can write two indexes
    /// within one mtime tick at the same size, and the cached copy is then kept: the
    /// tree is written from stale entries, naming a blob whose object was never
    /// written. That surfaced as `invalid object specified` at a random file, on about
    /// one build in six of the deepest case.
    fn index(&self) -> git2::Index {
        let mut index = self.repo.index().expect("open the index");
        index.read(true).expect("re-read the index from disk");

        index
    }

    fn head_commit(&self) -> Option<Commit<'_>> {
        self.repo
            .head()
            .ok()
            .and_then(|head| head.peel_to_commit().ok())
    }

    fn resolve(&self, revspec: &str) -> Commit<'_> {
        self.repo
            .revparse_single(revspec)
            .and_then(|object| object.peel_to_commit())
            .unwrap_or_else(|e| panic!("resolve {revspec} to a commit: {e}"))
    }
}

/// An index entry with no stat data, as `git update-index --cacheinfo` writes one.
fn index_entry(mode: u32, id: Oid, file_size: u32, path: &str) -> git2::IndexEntry {
    git2::IndexEntry {
        ctime: git2::IndexTime::new(0, 0),
        mtime: git2::IndexTime::new(0, 0),
        dev: 0,
        ino: 0,
        mode,
        uid: 0,
        gid: 0,
        file_size,
        id,
        flags: 0,
        flags_extended: 0,
        path: path.as_bytes().to_vec(),
    }
}
