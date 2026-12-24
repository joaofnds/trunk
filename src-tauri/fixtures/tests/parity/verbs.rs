//! The verbs both sides are driven with.

use std::path::{Path, PathBuf};

use trunk_fixtures::repo::{Repo, Signature};

/// The verbs a scenario is written in, so it can drive either side.
pub(crate) trait Build {
    fn write(&mut self, rel: &str, content: &str);
    fn add_all(&mut self);
    fn add(&mut self, rels: &[&str]);
    fn commit(&mut self, sig: Signature, msg: &str);
    fn commit_split(&mut self, author: Signature, committer: Signature, msg: &str);
    fn branch(&mut self, name: &str);
    fn branch_at(&mut self, name: &str, revspec: &str);
    fn checkout(&mut self, branch: &str);
    fn merge(&mut self, sig: Signature, msg: &str, heads: &[&str]);
    fn tag(&mut self, name: &str, revspec: &str);
    fn tag_annotated(&mut self, name: &str, sig: Signature, msg: &str);
    fn stash(&mut self, sig: Signature, msg: &str);
    fn stash_with_untracked(&mut self, sig: Signature, msg: &str);
    fn checkout_detached(&mut self, revspec: &str);
    fn gitlink(&mut self, rel: &str, oid: &str);
    fn checkout_orphan(&mut self, name: &str);
    fn rename_branch(&mut self, old: &str, new: &str);
    fn delete_branch(&mut self, name: &str);
    fn rm(&mut self, rel: &str);
    fn mv(&mut self, from: &str, to: &str);
    fn merge_ff(&mut self, branch: &str);
    fn reset_hard(&mut self, revspec: &str);
    /// A bare repository at `<dir>.remotes/<name>.git`, added as the remote `name`.
    fn remote(&mut self, name: &str);
    fn push(&mut self, remote: &str, branch: &str);
    fn push_tracking(&mut self, remote: &str, branch: &str);
    fn fetch(&mut self, remote: &str);
    /// A bare clone of this repository at `<dir>.remotes/<name>.git`.
    fn clone_bare(&mut self, name: &str);
    /// The bare repository `name` already beside the driver, added as a remote.
    fn remote_existing(&mut self, name: &str);
    fn config(&mut self, key: &str, value: &str);
    /// A merge that conflicts and stops; `msg` is `--no-ff -m <msg>`.
    fn merge_stopped(&mut self, msg: Option<&str>, branch: &str);
    /// A merge that does not conflict, stopped before its commit.
    fn merge_no_commit(&mut self, branch: &str);
    fn recheckout_diff3(&mut self, rel: &str);
}

pub(crate) fn remote_path(dir: &Path, name: &str) -> PathBuf {
    let side = dir.file_name().unwrap().to_str().unwrap();
    dir.parent()
        .unwrap()
        .join(format!("{side}.remotes"))
        .join(format!("{name}.git"))
}

impl Build for Repo {
    fn write(&mut self, rel: &str, content: &str) {
        Self::write(self, rel, content);
    }
    fn add_all(&mut self) {
        Self::add_all(self);
    }
    fn add(&mut self, rels: &[&str]) {
        Self::add(self, rels);
    }
    fn commit(&mut self, sig: Signature, msg: &str) {
        Self::commit(self, sig, msg);
    }
    fn commit_split(&mut self, author: Signature, committer: Signature, msg: &str) {
        Self::commit_split(self, author, committer, msg);
    }
    fn branch(&mut self, name: &str) {
        Self::branch(self, name);
    }
    fn branch_at(&mut self, name: &str, revspec: &str) {
        Self::branch_at(self, name, revspec);
    }
    fn checkout(&mut self, branch: &str) {
        Self::checkout(self, branch);
    }
    fn merge(&mut self, sig: Signature, msg: &str, heads: &[&str]) {
        Self::merge(self, sig, msg, heads);
    }
    fn tag(&mut self, name: &str, revspec: &str) {
        Self::tag(self, name, revspec);
    }
    fn tag_annotated(&mut self, name: &str, sig: Signature, msg: &str) {
        Self::tag_annotated(self, name, sig, msg);
    }
    fn stash(&mut self, sig: Signature, msg: &str) {
        Self::stash(self, sig, msg);
    }
    fn stash_with_untracked(&mut self, sig: Signature, msg: &str) {
        Self::stash_with_untracked(self, sig, msg);
    }
    fn checkout_detached(&mut self, revspec: &str) {
        Self::checkout_detached(self, revspec);
    }
    fn gitlink(&mut self, rel: &str, oid: &str) {
        Self::gitlink(self, rel, oid);
    }
    fn checkout_orphan(&mut self, name: &str) {
        Self::checkout_orphan(self, name);
    }
    fn rename_branch(&mut self, old: &str, new: &str) {
        Self::rename_branch(self, old, new);
    }
    fn delete_branch(&mut self, name: &str) {
        Self::delete_branch(self, name);
    }
    fn rm(&mut self, rel: &str) {
        Self::rm(self, rel);
    }
    fn mv(&mut self, from: &str, to: &str) {
        Self::mv(self, from, to);
    }
    fn merge_ff(&mut self, branch: &str) {
        Self::merge_ff(self, branch);
    }
    fn reset_hard(&mut self, revspec: &str) {
        Self::reset_hard(self, revspec);
    }
    fn remote(&mut self, name: &str) {
        let bare = remote_path(self.path(), name);
        drop(trunk_fixtures::repo::init_bare(&bare, None));
        Self::remote_add(self, name, &bare);
    }
    fn push(&mut self, remote: &str, branch: &str) {
        Self::push(self, remote, branch);
    }
    fn push_tracking(&mut self, remote: &str, branch: &str) {
        Self::push_tracking(self, remote, branch);
    }
    fn fetch(&mut self, remote: &str) {
        Self::fetch(self, remote);
    }
    fn clone_bare(&mut self, name: &str) {
        let bare = remote_path(self.path(), name);
        trunk_fixtures::repo::clone_bare(self.path(), &bare);
    }
    fn remote_existing(&mut self, name: &str) {
        let bare = remote_path(self.path(), name);
        Self::remote_add(self, name, &bare);
    }
    fn config(&mut self, key: &str, value: &str) {
        Self::config(self, key, value);
    }
    fn merge_stopped(&mut self, msg: Option<&str>, branch: &str) {
        Self::merge_stopped(self, msg, branch).expect("the merge conflicts");
    }
    fn merge_no_commit(&mut self, branch: &str) {
        Self::merge_no_commit(self, branch);
    }
    fn recheckout_diff3(&mut self, rel: &str) {
        Self::recheckout_diff3(self, rel);
    }
}
