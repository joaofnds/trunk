//! The verbs the case modules are written in: one repository, driven imperatively.
//!
//! Each writes the same bytes the git binary wrote for the shell corpus.

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use git2::build::CheckoutBuilder;
use git2::{Buf, Commit, Odb, Oid, Repository, RepositoryInitOptions, Time};

/// libgit2 gives its loose and pack backends priorities 1 and 2, and reads the highest
/// first.
const AHEAD_OF_THE_DISK_BACKENDS: i32 = 3;

const GITLINK_MODE: u32 = 0o160_000;

/// Who authors and commits: fixed per case so the author column is the same on every
/// machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identity {
    pub name: &'static str,
    pub email: &'static str,
}

impl Identity {
    /// This identity at a pinned instant, UTC.
    #[must_use]
    pub const fn at(self, secs: i64) -> Signature {
        Signature {
            identity: self,
            secs,
        }
    }
}

/// An identity at a pinned instant, offset zero: what the shell passed as
/// `GIT_AUTHOR_DATE` and `GIT_COMMITTER_DATE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Signature {
    identity: Identity,
    secs: i64,
}

impl Signature {
    #[must_use]
    pub const fn identity(self) -> Identity {
        self.identity
    }

    #[must_use]
    pub const fn secs(self) -> i64 {
        self.secs
    }

    fn to_git2(self) -> git2::Signature<'static> {
        git2::Signature::new(
            self.identity.name,
            self.identity.email,
            &Time::new(self.secs, 0),
        )
        .expect("a fixture identity is a valid signature")
    }
}

/// A merge the fixture expected to stop went through clean.
#[derive(Debug)]
pub struct MergeDidNotConflict {
    pub branch: String,
}

impl std::fmt::Display for MergeDidNotConflict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "merging {} did not conflict; the fixture proves nothing",
            self.branch
        )
    }
}

impl std::error::Error for MergeDidNotConflict {}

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

    /// Runs `build` with the objects it writes held in memory, then stores every object a
    /// commit reaches as one pack. Panics if a ref or the index names any other object,
    /// since that one is lost with the memory. Without it, n commits over loose objects
    /// read on the order of n² object headers, which a busy disk turns into minutes.
    pub fn in_one_pack(&mut self, build: impl FnOnce(&mut Self)) {
        let objects = self.repo.path().join("objects");
        let odb = Odb::new().expect("create an object database");
        let pending = odb
            .add_new_mempack_backend(AHEAD_OF_THE_DISK_BACKENDS)
            .expect("hold new objects in memory");
        odb.add_disk_alternate(objects.to_str().expect("a fixture path is utf-8"))
            .expect("read the objects already on disk");
        self.repo.set_odb(&odb).expect("send new objects to memory");

        build(self);

        let mut pack = Buf::new();
        pending
            .dump(&self.repo, &mut pack)
            .expect("pack the objects held in memory");
        self.repo = Repository::open(&self.workdir).expect("reopen on the disk's objects");
        let disk = self.repo.odb().expect("open the object database");
        let mut writer = disk.packwriter().expect("start writing a pack");
        writer.write_all(&pack).expect("write the pack");
        writer.commit().expect("index the pack");

        self.assert_every_name_resolves(&disk);
    }

    fn assert_every_name_resolves(&self, odb: &Odb<'_>) {
        let references = self.repo.references().expect("list the references");
        for reference in references.map(|reference| reference.expect("read a reference")) {
            if let Some(target) = reference.target() {
                assert!(
                    odb.exists(target),
                    "{} names {target}, which no commit reaches",
                    reference.name().unwrap_or("a reference")
                );
            }
        }
        for entry in self
            .index()
            .iter()
            .filter(|entry| entry.mode != GITLINK_MODE)
        {
            assert!(
                odb.exists(entry.id),
                "the index names {}, which no commit reaches",
                String::from_utf8_lossy(&entry.path)
            );
        }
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

    /// `git branch <name>` at HEAD.
    pub fn branch(&mut self, name: &str) {
        let head = self
            .head_commit()
            .expect("a branch needs a commit to point at");
        self.repo
            .branch(name, &head, false)
            .expect("create the branch");
    }

    /// `git branch <name> <revspec>`.
    pub fn branch_at(&mut self, name: &str, revspec: &str) {
        let commit = self.resolve(revspec);
        self.repo
            .branch(name, &commit, false)
            .expect("create the branch");
    }

    /// `git checkout <branch>`: HEAD moves to the branch and the worktree follows.
    pub fn checkout(&mut self, branch: &str) {
        self.repo
            .set_head(&format!("refs/heads/{branch}"))
            .expect("point HEAD at the branch");
        self.checkout_head();
    }

    /// `git merge --no-ff -m <msg> <heads...>`: one commit on HEAD with the current commit
    /// and every head as parents, each head's tree merged in order onto the running
    /// result (doc-45 §3.3). Panics if any head conflicts.
    pub fn merge(&mut self, sig: Signature, msg: &str, heads: &[&str]) -> Oid {
        let ours = self.head_commit().expect("a merge needs a HEAD commit");
        let theirs: Vec<Commit> = heads.iter().map(|head| self.resolve(head)).collect();
        let mut tree = ours.tree().expect("read the HEAD tree");
        for their in &theirs {
            let base_oid = self
                .repo
                .merge_base(ours.id(), their.id())
                .expect("find the merge base");
            let base_tree = self
                .repo
                .find_commit(base_oid)
                .and_then(|base| base.tree())
                .expect("read the base tree");
            let their_tree = their.tree().expect("read the merged head's tree");
            let mut merged = self
                .repo
                .merge_trees(&base_tree, &tree, &their_tree, None)
                .expect("merge the trees");
            assert!(
                !merged.has_conflicts(),
                "merging {} into HEAD conflicts; the fixture asked for a clean --no-ff merge",
                their.id()
            );
            let merged_oid = merged
                .write_tree_to(&self.repo)
                .expect("write the merged tree");
            tree = self
                .repo
                .find_tree(merged_oid)
                .expect("find the merged tree");
        }
        let mut parents = vec![&ours];
        parents.extend(theirs.iter());
        let signature = sig.to_git2();
        let merge = self
            .repo
            .commit(
                Some("HEAD"),
                &signature,
                &signature,
                &format!("{msg}\n"),
                &tree,
                &parents,
            )
            .expect("write the merge commit");
        self.checkout_head();

        merge
    }

    /// `git tag <name> <revspec>`.
    pub fn tag(&mut self, name: &str, revspec: &str) {
        let target = self
            .repo
            .revparse_single(revspec)
            .expect("resolve the tag target");
        self.repo
            .tag_lightweight(name, &target, false)
            .expect("create the tag");
    }

    /// `git tag -a <name> -m <msg>` on HEAD, at a pinned date.
    pub fn tag_annotated(&mut self, name: &str, sig: Signature, msg: &str) {
        let head = self
            .head_commit()
            .expect("an annotated tag needs a commit to point at");
        self.repo
            .tag(
                name,
                head.as_object(),
                &sig.to_git2(),
                &format!("{msg}\n"),
                false,
            )
            .expect("create the annotated tag");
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

    /// `git checkout --orphan <name>` followed by the removal of every tracked file, as
    /// cases 05 and 09 do it: an unborn branch, an empty index and a worktree holding only
    /// `.git`, so the next commit has no parent. Untracked files go too, which the
    /// corpus never has at that point.
    pub fn checkout_orphan(&mut self, name: &str) {
        self.repo
            .set_head(&format!("refs/heads/{name}"))
            .expect("point HEAD at the unborn branch");
        let mut index = self.index();
        index.clear().expect("empty the index");
        index.write().expect("write the index");
        for entry in std::fs::read_dir(&self.workdir).expect("list the worktree") {
            let path = entry.expect("read a worktree entry").path();
            if path.file_name().is_some_and(|name| name == ".git") {
                continue;
            }
            if path.is_dir() {
                std::fs::remove_dir_all(&path).expect("empty the worktree");
            } else {
                std::fs::remove_file(&path).expect("empty the worktree");
            }
        }
    }

    /// `git branch -M <old> <new>`; HEAD follows when it pointed at the old name.
    pub fn rename_branch(&mut self, old: &str, new: &str) {
        self.repo
            .find_branch(old, git2::BranchType::Local)
            .expect("find the branch to rename")
            .rename(new, true)
            .expect("rename the branch");
    }

    /// `git branch -D <name>`.
    pub fn delete_branch(&mut self, name: &str) {
        self.repo
            .find_branch(name, git2::BranchType::Local)
            .expect("find the branch to delete")
            .delete()
            .expect("delete the branch");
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

    /// `git merge <branch>` where the branch descends from HEAD: the current branch's ref
    /// moves to the tip and the worktree follows; no commit is made.
    pub fn merge_ff(&mut self, branch: &str) {
        let head = self.repo.head().expect("a fast-forward needs a HEAD");
        let current = head.name().expect("a reference name is utf-8").to_owned();
        let ours = head.target().expect("HEAD points at a commit");
        let target = self.resolve(branch).id();
        assert!(
            self.repo
                .graph_descendant_of(target, ours)
                .expect("compare the two tips"),
            "{branch} does not descend from HEAD; the fixture asked for a fast-forward"
        );
        self.repo
            .reference(
                &current,
                target,
                true,
                &format!("merge {branch}: Fast-forward"),
            )
            .expect("move the branch to the tip");
        self.checkout_head();
    }

    /// `git reset --hard <revspec>`.
    pub fn reset_hard(&mut self, revspec: &str) {
        let commit = self.resolve(revspec);
        self.repo
            .reset(commit.as_object(), git2::ResetType::Hard, None)
            .expect("reset to the commit");
    }

    /// `git remote add <name> <path>`, with the default fetch refspec.
    pub fn remote_add(&mut self, name: &str, path: &Path) {
        self.repo
            .remote(name, path.to_str().expect("a fixture path is utf-8"))
            .expect("add the remote");
    }

    /// `git push [-u] <remote> <branch>` to a local bare remote. libgit2 updates
    /// `refs/remotes/<remote>/<branch>` after the push through the remote's fetch
    /// refspec, as git does. With `set_upstream`, `branch.<branch>.remote` and `.merge`
    /// are set as `-u` sets them.
    pub fn push(&mut self, remote: &str, branch: &str, set_upstream: bool) {
        self.refuse_non_fast_forward_push(remote, branch);
        let refspec = format!("refs/heads/{branch}:refs/heads/{branch}");
        self.repo
            .find_remote(remote)
            .expect("find the remote")
            .push(&[refspec.as_str()], None)
            .expect("push the branch");
        if set_upstream {
            self.config(&format!("branch.{branch}.remote"), remote);
            self.config(
                &format!("branch.{branch}.merge"),
                &format!("refs/heads/{branch}"),
            );
        }
    }

    /// libgit2's local transport overwrites the remote's ref; git refuses a push that
    /// does not fast-forward it.
    fn refuse_non_fast_forward_push(&self, remote: &str, branch: &str) {
        let handle = self.repo.find_remote(remote).expect("find the remote");
        let url = handle.url().expect("a remote url is utf-8");
        let Ok(bare) = Repository::open(url) else {
            return;
        };
        let Ok(their_tip) = bare.refname_to_id(&format!("refs/heads/{branch}")) else {
            return;
        };
        let our_tip = self.resolve(&format!("refs/heads/{branch}")).id();
        let fast_forward = our_tip == their_tip
            || self
                .repo
                .graph_descendant_of(our_tip, their_tip)
                .expect("compare the two tips");
        assert!(
            fast_forward,
            "push {remote} {branch}: not a fast-forward, git would reject it"
        );
    }

    /// `git fetch <remote>` through the remote's configured refspec. Like git, the first
    /// fetch also records the remote's HEAD as `refs/remotes/<remote>/HEAD` when it names a
    /// branch that was fetched; libgit2 leaves that to the caller.
    pub fn fetch(&mut self, remote: &str) {
        let mut handle = self.repo.find_remote(remote).expect("find the remote");
        handle
            .fetch(&[] as &[&str], None, None)
            .expect("fetch the remote");
        let remote_head = format!("refs/remotes/{remote}/HEAD");
        if self.repo.find_reference(&remote_head).is_ok() {
            return;
        }
        let url = handle.url().expect("a remote url is utf-8");
        let Some(branch) = head_branch_of(url) else {
            return;
        };
        let tracked = format!("refs/remotes/{remote}/{branch}");
        if self.repo.find_reference(&tracked).is_err() {
            return;
        }
        self.repo
            .reference_symbolic(&remote_head, &tracked, false, "remote HEAD")
            .expect("record the remote's HEAD");
    }

    /// `git merge [--no-ff -m <msg>] <branch>` for a merge that conflicts and stops:
    /// `MERGE_HEAD`, an index with unmerged stages, and markers reading `<<<<<<< HEAD` and
    /// `>>>>>>> <branch>` as git writes them (doc-45 §3.3). libgit2's `MERGE_MSG` text and
    /// `MERGE_MODE` differ from git's, so both are overwritten with git's bytes. `AUTO_MERGE` is
    /// git-only bookkeeping Trunk never reads and is not written. A merge that does not
    /// conflict is an error: the fixture asked for a stopped one.
    ///
    /// Without a message the subject is git's `Merge branch '<branch>'`, which git only
    /// writes that way for a local branch merged into main or master; any other shape
    /// panics rather than guess git's wording.
    ///
    /// # Errors
    ///
    /// Returns [`MergeDidNotConflict`] when the merge went through.
    pub fn merge_stopped(
        &mut self,
        msg: Option<&str>,
        branch: &str,
    ) -> Result<(), MergeDidNotConflict> {
        if msg.is_none() {
            self.refuse_unspelled_merge_subject(branch);
        }
        let conflicted = self.start_merge(branch);
        if conflicted.is_empty() {
            return Err(MergeDidNotConflict {
                branch: branch.to_owned(),
            });
        }

        let subject = msg.map_or_else(|| format!("Merge branch '{branch}'"), str::to_owned);
        std::fs::write(
            self.repo.path().join("MERGE_MSG"),
            merge_msg(&subject, &conflicted),
        )
        .expect("write MERGE_MSG");
        let mode = if msg.is_some() { "no-ff" } else { "" };
        std::fs::write(self.repo.path().join("MERGE_MODE"), mode).expect("write MERGE_MODE");

        Ok(())
    }

    /// `git merge --no-commit --no-ff <branch>` for a merge that does not conflict: the
    /// merged index and working tree, `MERGE_HEAD`, and git's `MERGE_MSG` and `MERGE_MODE` in
    /// place of libgit2's. A merge that conflicts panics, since that one is
    /// `merge_stopped`'s. The subject is spelled as `merge_stopped` spells it without a
    /// message, under the same refusal.
    pub fn merge_no_commit(&mut self, branch: &str) {
        self.refuse_unspelled_merge_subject(branch);
        let conflicted = self.start_merge(branch);
        assert!(
            conflicted.is_empty(),
            "merge_no_commit {branch} conflicted in {conflicted:?}; use merge_stopped"
        );

        std::fs::write(
            self.repo.path().join("MERGE_MSG"),
            format!("Merge branch '{branch}'\n"),
        )
        .expect("write MERGE_MSG");
        std::fs::write(self.repo.path().join("MERGE_MODE"), "no-ff").expect("write MERGE_MODE");
    }

    /// Merges `branch` into the index and working tree with libgit2, leaving `MERGE_HEAD`,
    /// and returns the paths it conflicted in.
    fn start_merge(&self, branch: &str) -> Vec<String> {
        let their = self.resolve(branch).id();
        let annotated = self
            .repo
            .find_annotated_commit(their)
            .expect("annotate the merged head");
        let mut checkout = CheckoutBuilder::new();
        checkout
            .our_label("HEAD")
            .their_label(branch)
            .conflict_style_merge(true);
        self.repo
            .merge(&[&annotated], None, Some(&mut checkout))
            .expect("start the merge");

        self.conflicted_paths()
    }

    /// The distinct conflicted paths, as `git diff --name-only --diff-filter=U` lists them:
    /// in git's index order, which is bytewise even where libgit2 sorts its index
    /// case-insensitively.
    #[must_use]
    pub fn conflicted_paths(&self) -> Vec<String> {
        let index = self.index();
        let mut paths: Vec<String> = Vec::new();
        for conflict in index.conflicts().expect("list the conflicts") {
            let conflict = conflict.expect("read a conflict");
            let entry = [conflict.our, conflict.their, conflict.ancestor]
                .into_iter()
                .flatten()
                .next()
                .expect("a conflict has an entry");
            let path = String::from_utf8_lossy(&entry.path).into_owned();
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
        paths.sort();

        paths
    }

    fn refuse_unspelled_merge_subject(&self, branch: &str) {
        let head = self.repo.head().expect("a merge needs a HEAD");
        let onto = head.shorthand().unwrap_or_default();
        assert!(
            head.is_branch() && (onto == "main" || onto == "master"),
            "merging {branch} without a message onto {onto}: git would write \
             \"into {onto}\" and this verb does not spell that; pass the message"
        );
        assert!(
            self.repo
                .find_branch(branch, git2::BranchType::Local)
                .is_ok(),
            "merging {branch} without a message: git words a non-branch merge \
             differently and this verb does not spell that; pass the message"
        );
    }

    /// `git checkout -m -- <rel>; git add -- <rel>; git reset -- <rel>` under
    /// `merge.conflictstyle diff3` (doc-45 §3.4): the file is rewritten with diff3 markers,
    /// staged, then unstaged, so git calls it resolved while it still holds the markers.
    pub fn recheckout_diff3(&mut self, rel: &str) {
        let mut checkout = CheckoutBuilder::new();
        checkout
            .force()
            .conflict_style_diff3(true)
            .ancestor_label("base")
            .path(rel);
        self.repo
            .checkout_index(None, Some(&mut checkout))
            .expect("re-check out the conflicted file");
        let mut index = self.index();
        index.add_path(Path::new(rel)).expect("stage the file");
        index.write().expect("write the index");
        let head = self.head_commit().expect("a merge in progress has a HEAD");
        self.repo
            .reset_default(Some(head.as_object()), std::iter::once(rel))
            .expect("unstage the file again");
    }

    /// `git checkout --detach <revspec>`.
    pub fn checkout_detached(&mut self, revspec: &str) {
        let commit = self.resolve(revspec);
        self.repo
            .set_head_detached(commit.id())
            .expect("detach HEAD at the commit");
        self.checkout_head();
    }

    /// `git stash push -q [-u] -m <msg>` at a pinned date, byte for byte (doc-45 §3.2).
    /// Not `stash_save`: it ends the WIP commit's message with a newline git does not
    /// write, which moves every stash OID. The index helper commit and the untracked
    /// helper commit do end with one. The reflog entry is rewritten under the pinned
    /// signature, because the ref update logs under the config identity and the wall
    /// clock. Panics when there is nothing to stash, where git would make no stash.
    #[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
    pub fn stash(&mut self, sig: Signature, msg: &str, include_untracked: bool) -> Oid {
        let head = self.repo.head().expect("a stash needs a HEAD");
        let head_commit = head.peel_to_commit().expect("HEAD points at a commit");
        let branch = if head.is_branch() {
            head.shorthand().expect("a branch name is utf-8")
        } else {
            "(no branch)"
        };
        let abbrev = &head_commit.id().to_string()[..7];
        let subject = head_commit
            .summary()
            .expect("a fixture commit message is utf-8")
            .unwrap_or_default();
        let base = format!("{branch}: {abbrev} {subject}");
        let signature = sig.to_git2();

        let mut index = self.index();
        let index_tree = self
            .repo
            .find_tree(index.write_tree().expect("write the index tree"))
            .expect("find the index tree");
        let index_commit = self
            .repo
            .commit(
                None,
                &signature,
                &signature,
                &format!("index on {base}\n"),
                &index_tree,
                &[&head_commit],
            )
            .expect("write the index helper commit");
        let mut parents = vec![
            head_commit.clone(),
            self.repo
                .find_commit(index_commit)
                .expect("find the index helper commit"),
        ];

        let untracked = if include_untracked {
            let (commit, paths) = self.untracked_commit(&signature, &base);
            if let Some(commit) = commit {
                parents.push(
                    self.repo
                        .find_commit(commit)
                        .expect("find the untracked helper commit"),
                );
            }
            paths
        } else {
            Vec::new()
        };

        index
            .update_all(["*"], None)
            .expect("stage the tracked edits for the stash");
        let wip_tree = self
            .repo
            .find_tree(
                index
                    .write_tree_to(&self.repo)
                    .expect("write the worktree tree"),
            )
            .expect("find the worktree tree");
        let head_tree = head_commit.tree().expect("read the HEAD tree").id();
        assert!(
            index_tree.id() != head_tree || wip_tree.id() != head_tree || !untracked.is_empty(),
            "nothing to stash on {branch}: git makes no stash here, so the fixture is wrong"
        );
        let parent_refs: Vec<&Commit> = parents.iter().collect();
        let message = format!("On {branch}: {msg}");
        let wip = self
            .repo
            .commit(
                None,
                &signature,
                &signature,
                &message,
                &wip_tree,
                &parent_refs,
            )
            .expect("write the stash commit");

        self.repo
            .reference_ensure_log("refs/stash")
            .expect("ensure the stash reflog exists");
        self.repo
            .reference("refs/stash", wip, true, &message)
            .expect("point refs/stash at the stash commit");
        let mut log = self
            .repo
            .reflog("refs/stash")
            .expect("read the stash reflog");
        log.remove(0, false)
            .expect("drop the entry the ref update logged");
        log.append(wip, &signature, Some(&message))
            .expect("log the stash under the pinned signature");
        log.write().expect("write the stash reflog");

        self.repo
            .reset(head_commit.as_object(), git2::ResetType::Hard, None)
            .expect("reset the worktree to HEAD");
        for path in untracked {
            std::fs::remove_file(&path).expect("remove the stashed untracked file");
            self.remove_emptied_directories(&path);
        }

        wip
    }

    /// The `untracked files on …` helper commit: a tree of every untracked file, which
    /// `git stash -u` then deletes from the worktree. `None` when nothing is untracked,
    /// where git writes no helper commit.
    fn untracked_commit(
        &self,
        signature: &git2::Signature<'_>,
        base: &str,
    ) -> (Option<Oid>, Vec<PathBuf>) {
        let mut tree_index = git2::Index::new().expect("create an in-memory index");
        let mut paths = Vec::new();
        for rel in self.untracked_paths() {
            let path = self.workdir.join(&rel);
            let (mode, bytes) = untracked_blob(&path);
            let blob = self.repo.blob(&bytes).expect("write the untracked blob");
            tree_index
                .add(&index_entry(
                    mode,
                    blob,
                    u32::try_from(bytes.len()).expect("a fixture file is under 4 GiB"),
                    &rel,
                ))
                .expect("add the untracked file to the helper tree");
            paths.push(path);
        }
        if paths.is_empty() {
            return (None, paths);
        }
        let tree = self
            .repo
            .find_tree(
                tree_index
                    .write_tree_to(&self.repo)
                    .expect("write the untracked tree"),
            )
            .expect("find the untracked tree");
        let commit = self
            .repo
            .commit(
                None,
                signature,
                signature,
                &format!("untracked files on {base}\n"),
                &tree,
                &[],
            )
            .expect("write the untracked helper commit");

        (Some(commit), paths)
    }

    /// Every untracked file, relative to the worktree root.
    fn untracked_paths(&self) -> Vec<String> {
        let mut options = git2::StatusOptions::new();
        options.include_untracked(true).recurse_untracked_dirs(true);
        #[expect(clippy::disallowed_methods, reason = "no fixture is a sparse checkout")]
        let statuses = self
            .repo
            .statuses(Some(&mut options))
            .expect("read the worktree status");

        statuses
            .iter()
            .filter(|entry| entry.status().contains(git2::Status::WT_NEW))
            .map(|entry| entry.path().expect("a status path is utf-8").to_owned())
            .collect()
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

    fn checkout_head(&self) {
        self.repo
            .checkout_head(Some(CheckoutBuilder::new().force()))
            .expect("make the worktree match HEAD");
    }
}

/// The index mode and blob bytes git stores for an untracked path: a symlink as its
/// target text, an executable as 100755, anything else as 100644.
fn untracked_blob(path: &Path) -> (u32, Vec<u8>) {
    use std::os::unix::fs::PermissionsExt as _;

    let metadata = std::fs::symlink_metadata(path).expect("stat the untracked path");
    if metadata.file_type().is_symlink() {
        let target = std::fs::read_link(path).expect("read the symlink target");
        return (0o120_000, target.as_os_str().as_encoded_bytes().to_vec());
    }
    let bytes = std::fs::read(path).expect("read the untracked file");
    let mode = if metadata.permissions().mode() & 0o111 != 0 {
        0o100_755
    } else {
        0o100_644
    };

    (mode, bytes)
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

/// `git init --bare [-b <initial_branch>] <path>`. Without a branch libgit2 names the
/// unborn HEAD `master`, as git does with no `init.defaultBranch`.
#[must_use]
pub fn init_bare(path: &Path, initial_branch: Option<&str>) -> Repository {
    let mut options = RepositoryInitOptions::new();
    options.bare(true);
    if let Some(branch) = initial_branch {
        options.initial_head(branch);
    }

    Repository::init_opts(path, &options).expect("init the bare repository")
}

/// `git clone --bare <src> <dst>`.
///
/// A bare repository whose HEAD names the source's branch, its heads mirrored under `refs/heads/*`, every tag brought along, and only
/// `remote.origin.url` in its config. libgit2's own bare clone puts the heads under
/// `refs/remotes/origin/*` and writes a fetch refspec, so the clone is spelled out.
pub fn clone_bare(src: &Path, dst: &Path) {
    let source = Repository::open(src).expect("open the repository to clone");
    let head = source.head().expect("the source has a HEAD");
    assert!(
        head.is_branch(),
        "clone_bare: the source HEAD is not on a branch"
    );
    let branch = head.shorthand().expect("a branch name is utf-8");
    let url = src.to_str().expect("a fixture path is utf-8");
    let clone = init_bare(dst, Some(branch));
    clone
        .config()
        .expect("open the clone's config")
        .set_str("remote.origin.url", url)
        .expect("record the clone's origin");
    let mirror = "+refs/heads/*:refs/heads/*";
    let mut origin = clone.remote_anonymous(url).expect("address the source");
    let mut options = git2::FetchOptions::new();
    options.download_tags(git2::AutotagOption::All);
    origin
        .fetch(&[mirror], Some(&mut options), None)
        .expect("fetch the source's heads into the clone");
}

/// The branch a local repository's HEAD names, when it names one.
fn head_branch_of(path: &str) -> Option<String> {
    let repo = Repository::open(path).ok()?;
    let head = repo.find_reference("HEAD").ok()?;
    let target = head.symbolic_target().ok()??;

    target.strip_prefix("refs/heads/").map(str::to_owned)
}

/// git's `MERGE_MSG` for a stopped merge: the subject, a blank line, and the conflicted
/// paths under `# Conflicts:`, one tab-indented per line.
fn merge_msg(subject: &str, conflicted: &[String]) -> String {
    let mut message = format!("{subject}\n\n# Conflicts:\n");
    for path in conflicted {
        writeln!(message, "#\t{path}").expect("writing to a String cannot fail");
    }

    message
}
