use std::path::Path;

use super::clock::{Clock, pinned_signature};
use super::commits::{commit_index, head_commit, write_branch};
use super::refs;
#[cfg(unix)]
use crate::test_repo::make_executable;

pub(super) enum BuildStep {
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

pub struct RemoteCommit {
    pub remote: String,
    pub branch: String,
    pub path: String,
    pub content: String,
    pub message: String,
}

impl BuildStep {
    const fn needs_branch_written(&self) -> bool {
        match self {
            Self::WriteFile { .. } | Self::RemoveFile { .. } | Self::Commit { .. } => false,
            #[cfg(unix)]
            Self::MakeExecutable { .. } => false,
            _ => true,
        }
    }
}

pub(super) struct Build<'a> {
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
    pub(super) fn start(root: &'a Path) -> Self {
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

    pub(super) const fn repository(&mut self) -> &mut git2::Repository {
        &mut self.repo
    }

    pub(super) fn run_all(&mut self, steps: &[BuildStep]) {
        for step in steps {
            self.run(step);
        }

        self.finish();
    }

    fn finish(&mut self) {
        self.write_unwritten_tip();
        self.write_index();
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
            BuildStep::Branch { name } => refs::branch(&self.repo, name),
            BuildStep::Checkout { name } => refs::checkout(&self.repo, name),
            BuildStep::Merge { branch } => self.merge(branch),
            BuildStep::Conflict { branch } => refs::conflict(&self.repo, branch),
            BuildStep::Tag { name } => refs::tag(&self.repo, name),
            BuildStep::Stash { message } => self.stash(message.as_deref()),
            BuildStep::Remote { name } => refs::remote(&self.repo, self.root, name),
            BuildStep::Tracking { remote, branch } => refs::tracking(&self.repo, remote, branch),
            BuildStep::Pushed { remote, branch } => refs::pushed(&self.repo, remote, branch),
            BuildStep::RemoteCommit(commit) => self.remote_commit(commit),
        }
    }

    /// This index is written after the edits it must show, so git would miss one that kept the
    /// size and fell in the same clock tick as the version it replaced. With the recorded time
    /// cleared, git compares the file's content.
    fn write_index(&self) {
        let mut index = self.repo.index().unwrap();
        for change in &self.pending {
            if let PendingChange::Add(path) = change
                && let Some(mut entry) = index.get_path(Path::new(path), 0)
            {
                entry.mtime = git2::IndexTime::new(0, 0);
                index.add(&entry).unwrap();
            }
        }

        index.write().unwrap();
    }

    fn write_unwritten_tip(&mut self) {
        if let Some(tip) = self.unwritten_tip.take() {
            write_branch(&self.repo, tip);
        }
    }

    fn write_file(&mut self, path: &str, content: &[u8]) {
        let full_path = self.root.join(path);
        if let Some(parent) = full_path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&full_path, content).unwrap();
        self.pending.push(PendingChange::Add(path.to_string()));
    }

    fn remove_file(&mut self, path: &str) {
        std::fs::remove_file(self.root.join(path)).unwrap();
        self.pending.push(PendingChange::Remove(path.to_string()));
    }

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

enum PendingChange {
    Add(String),
    Remove(String),
}

#[cfg(test)]
mod tests;
