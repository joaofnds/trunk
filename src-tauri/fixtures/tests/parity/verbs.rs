use std::path::{Path, PathBuf};

use trunk_fixtures::repo::{Repo, Signature};

pub(crate) trait Build {
    fn write(&mut self, path: &str, content: &str);
    fn add_all(&mut self);
    fn add(&mut self, paths: &[&str]);
    fn commit(&mut self, signature: Signature, message: &str);
    fn commit_split(&mut self, author: Signature, committer: Signature, message: &str);
    fn branch(&mut self, name: &str);
    fn branch_at(&mut self, name: &str, revspec: &str);
    fn checkout(&mut self, branch: &str);
    fn merge(&mut self, signature: Signature, message: &str, heads: &[&str]);
    fn tag(&mut self, name: &str, revspec: &str);
    fn tag_annotated(&mut self, name: &str, signature: Signature, message: &str);
    fn stash(&mut self, signature: Signature, message: &str);
    fn stash_with_untracked(&mut self, signature: Signature, message: &str);
    fn checkout_detached(&mut self, revspec: &str);
    fn gitlink(&mut self, path: &str, oid: &str);
    fn checkout_orphan(&mut self, name: &str);
    fn rename_branch(&mut self, old: &str, new: &str);
    fn delete_branch(&mut self, name: &str);
    fn rm(&mut self, path: &str);
    fn mv(&mut self, from: &str, to: &str);
    fn merge_ff(&mut self, branch: &str);
    fn reset_hard(&mut self, revspec: &str);
    fn remote(&mut self, name: &str);
    fn push(&mut self, remote: &str, branch: &str);
    fn push_tracking(&mut self, remote: &str, branch: &str);
    fn fetch(&mut self, remote: &str);
    fn clone_bare(&mut self, name: &str);
    fn remote_existing(&mut self, name: &str);
    fn config(&mut self, key: &str, value: &str);
    fn merge_stopped(&mut self, message: Option<&str>, branch: &str);
    fn merge_no_commit(&mut self, branch: &str);
    fn recheckout_diff3(&mut self, path: &str);
}

pub(crate) fn remote_path(dir: &Path, name: &str) -> PathBuf {
    let side = dir.file_name().unwrap().to_str().unwrap();
    dir.parent()
        .unwrap()
        .join(format!("{side}.remotes"))
        .join(format!("{name}.git"))
}

impl Build for Repo {
    fn write(&mut self, path: &str, content: &str) {
        Self::write(self, path, content);
    }
    fn add_all(&mut self) {
        Self::add_all(self);
    }
    fn add(&mut self, paths: &[&str]) {
        Self::add(self, paths);
    }
    fn commit(&mut self, signature: Signature, message: &str) {
        Self::commit(self, signature, message);
    }
    fn commit_split(&mut self, author: Signature, committer: Signature, message: &str) {
        Self::commit_split(self, author, committer, message);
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
    fn merge(&mut self, signature: Signature, message: &str, heads: &[&str]) {
        Self::merge(self, signature, message, heads);
    }
    fn tag(&mut self, name: &str, revspec: &str) {
        Self::tag(self, name, revspec);
    }
    fn tag_annotated(&mut self, name: &str, signature: Signature, message: &str) {
        Self::tag_annotated(self, name, signature, message);
    }
    fn stash(&mut self, signature: Signature, message: &str) {
        Self::stash(self, signature, message);
    }
    fn stash_with_untracked(&mut self, signature: Signature, message: &str) {
        Self::stash_with_untracked(self, signature, message);
    }
    fn checkout_detached(&mut self, revspec: &str) {
        Self::checkout_detached(self, revspec);
    }
    fn gitlink(&mut self, path: &str, oid: &str) {
        Self::gitlink(self, path, oid);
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
    fn rm(&mut self, path: &str) {
        Self::rm(self, path);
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
    fn merge_stopped(&mut self, message: Option<&str>, branch: &str) {
        Self::merge_stopped(self, message, branch).expect("the merge conflicts");
    }
    fn merge_no_commit(&mut self, branch: &str) {
        Self::merge_no_commit(self, branch);
    }
    fn recheckout_diff3(&mut self, path: &str) {
        Self::recheckout_diff3(self, path);
    }
}
