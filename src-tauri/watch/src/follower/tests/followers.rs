use std::path::PathBuf;

use git2::Repository;
use tempfile::TempDir;
use trunk_git::test_repo::{commit_files, fixture};

use crate::batch::{Batch, Filter};
use crate::follower::Follower;
use crate::git_dirs::{GitDirs, PathKind};
use crate::writers::Writers;

pub(super) fn follower() -> (TempDir, Repository, Follower, PathBuf) {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("src.rs", Some("fn main() {}\n"))]);
    let root = dir.path().canonicalize().unwrap();
    let filter = Filter::of(&root, GitDirs::of(&repo).unwrap());
    let follower = Follower::new(filter, Writers::of(&repo));

    (dir, repo, follower, root)
}

pub(super) fn edit(relative: &str) -> Batch {
    Batch::Paths(vec![(relative.into(), PathKind::Worktree)])
}
