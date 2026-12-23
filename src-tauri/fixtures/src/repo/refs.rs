//! Branches, tags and where HEAD is.

use git2::build::CheckoutBuilder;

use super::{Repo, Signature};

impl Repo {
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

    /// `git checkout --detach <revspec>`.
    pub fn checkout_detached(&mut self, revspec: &str) {
        let commit = self.resolve(revspec);
        self.repo
            .set_head_detached(commit.id())
            .expect("detach HEAD at the commit");
        self.checkout_head();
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

    /// `git reset --hard <revspec>`.
    pub fn reset_hard(&mut self, revspec: &str) {
        let commit = self.resolve(revspec);
        self.repo
            .reset(commit.as_object(), git2::ResetType::Hard, None)
            .expect("reset to the commit");
    }

    pub(super) fn checkout_head(&self) {
        self.repo
            .checkout_head(Some(CheckoutBuilder::new().force()))
            .expect("make the worktree match HEAD");
    }
}
