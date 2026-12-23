//! Stashes, with the bytes `git stash push` writes.

use git2::{Commit, Oid, Tree};
use std::path::Path;

use super::{Repo, Signature, index_entry};

impl Repo {
    /// `git stash push -q -m <msg>` at a pinned date, byte for byte (doc-45 §3.2).
    /// Not `stash_save`: it ends the WIP commit's message with a newline git does not
    /// write, which moves every stash OID. The index helper commit and the untracked
    /// helper commit do end with one. Panics when there is nothing to stash, where git
    /// would make no stash.
    pub fn stash(&mut self, sig: Signature, msg: &str) -> Oid {
        self.stash_with(sig, msg, &[])
    }

    /// `git stash push -q -u -m <msg>`, which takes the untracked files along.
    pub fn stash_with_untracked(&mut self, sig: Signature, msg: &str) -> Oid {
        self.stash_with(sig, msg, &self.untracked_paths())
    }

    fn stash_with(&self, sig: Signature, msg: &str, untracked: &[String]) -> Oid {
        let signature = sig.to_git2();
        let head = self.head_commit().expect("a stash needs a HEAD commit");
        let branch = self.stashed_branch();
        let base = format!("{branch}: {}", described(&head));

        let mut index = self.index();
        let index_tree = self.tree_of(&mut index);
        let mut parents = vec![
            head.clone(),
            self.helper_commit(
                &signature,
                &format!("index on {base}\n"),
                &index_tree,
                &[&head],
            ),
        ];
        if !untracked.is_empty() {
            parents.push(self.helper_commit(
                &signature,
                &format!("untracked files on {base}\n"),
                &self.tree_of_untracked(untracked),
                &[],
            ));
        }

        index
            .update_all(["*"], None)
            .expect("stage the tracked edits for the stash");
        let wip_tree = self.tree_of(&mut index);
        let head_tree = head.tree_id();
        assert!(
            index_tree.id() != head_tree || wip_tree.id() != head_tree || !untracked.is_empty(),
            "nothing to stash on {branch}: git makes no stash here, so the fixture is wrong"
        );

        let message = format!("On {branch}: {msg}");
        let parents: Vec<&Commit> = parents.iter().collect();
        let wip = self.helper_commit(&signature, &message, &wip_tree, &parents);
        self.log_stash(wip.id(), &signature, &message);
        self.clean_worktree(&head, untracked);

        wip.id()
    }

    /// How git names the branch a stash was made on.
    fn stashed_branch(&self) -> String {
        let head = self.repo.head().expect("a stash needs a HEAD");
        if !head.is_branch() {
            return "(no branch)".to_owned();
        }

        head.shorthand().expect("a branch name is utf-8").to_owned()
    }

    fn tree_of(&self, index: &mut git2::Index) -> Tree<'_> {
        let tree = index
            .write_tree_to(&self.repo)
            .expect("write the index as a tree");

        self.repo.find_tree(tree).expect("find the written tree")
    }

    fn tree_of_untracked(&self, untracked: &[String]) -> Tree<'_> {
        let mut index = git2::Index::new().expect("create an in-memory index");
        for rel in untracked {
            let (mode, bytes) = untracked_blob(&self.workdir.join(rel));
            let blob = self.repo.blob(&bytes).expect("write the untracked blob");
            let size = u32::try_from(bytes.len()).expect("a fixture file is under 4 GiB");
            index
                .add(&index_entry(mode, blob, size, rel))
                .expect("add the untracked file to the helper tree");
        }

        self.tree_of(&mut index)
    }

    /// A commit no reference moves to.
    fn helper_commit(
        &self,
        signature: &git2::Signature<'_>,
        message: &str,
        tree: &Tree<'_>,
        parents: &[&Commit<'_>],
    ) -> Commit<'_> {
        let commit = self
            .repo
            .commit(None, signature, signature, message, tree, parents)
            .expect("write a commit of the stash");

        self.repo
            .find_commit(commit)
            .expect("find the written commit")
    }

    /// Points `refs/stash` at the stash. The reflog entry is rewritten under the pinned
    /// signature, because the ref update logs under the config identity and the wall
    /// clock.
    fn log_stash(&self, wip: Oid, signature: &git2::Signature<'_>, message: &str) {
        self.repo
            .reference_ensure_log("refs/stash")
            .expect("ensure the stash reflog exists");
        self.repo
            .reference("refs/stash", wip, true, message)
            .expect("point refs/stash at the stash commit");

        let mut log = self
            .repo
            .reflog("refs/stash")
            .expect("read the stash reflog");
        log.remove(0, false)
            .expect("drop the entry the ref update logged");
        log.append(wip, signature, Some(message))
            .expect("log the stash under the pinned signature");
        log.write().expect("write the stash reflog");
    }

    /// Leaves the worktree as HEAD has it, with the stashed untracked files gone.
    fn clean_worktree(&self, head: &Commit<'_>, untracked: &[String]) {
        self.repo
            .reset(head.as_object(), git2::ResetType::Hard, None)
            .expect("reset the worktree to HEAD");
        for rel in untracked {
            let path = self.workdir.join(rel);
            std::fs::remove_file(&path).expect("remove the stashed untracked file");
            self.remove_emptied_directories(&path);
        }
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
}

/// A commit as git names it in a stash's messages: its short id and its subject.
fn described(commit: &Commit<'_>) -> String {
    let subject = commit
        .summary()
        .expect("a fixture commit message is utf-8")
        .unwrap_or_default();

    format!("{} {subject}", &commit.id().to_string()[..7])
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
