//! Merges, and the state one leaves when it stops.

use git2::build::CheckoutBuilder;
use git2::{Commit, Oid};
use std::fmt::Write as _;
use std::path::Path;

use super::{Repo, Signature};

impl Repo {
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

/// git's `MERGE_MSG` for a stopped merge: the subject, a blank line, and the conflicted
/// paths under `# Conflicts:`, one tab-indented per line.
fn merge_msg(subject: &str, conflicted: &[String]) -> String {
    let mut message = format!("{subject}\n\n# Conflicts:\n");
    for path in conflicted {
        writeln!(message, "#\t{path}").expect("writing to a String cannot fail");
    }

    message
}
