use std::path::PathBuf;

use git2::Repository;
use tempfile::TempDir;
use trunk_git::test_repo::{commit_files, fixture};

pub(super) fn committed() -> (TempDir, Repository, PathBuf) {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a.txt", Some("a\n"))]);
    let root = dir.path().canonicalize().unwrap();

    (dir, repo, root)
}

/// A linked worktree whose own git directory lies outside the one it shares.
pub(super) struct WorktreeWithItsGitDirectoryApart {
    _main: TempDir,
    _apart: TempDir,
    pub(super) root: PathBuf,
    pub(super) shared: PathBuf,
    pub(super) own: PathBuf,
}

pub(super) fn worktree_with_its_git_directory_apart() -> WorktreeWithItsGitDirectoryApart {
    let (main, repo, _) = committed();
    let apart = TempDir::new().unwrap();
    let root = apart.path().join("linked");
    repo.worktree("linked", &root, None).unwrap();
    let shared = main.path().join(".git");
    let own = apart.path().join("private");
    std::fs::rename(shared.join("worktrees/linked"), &own).unwrap();
    std::fs::write(root.join(".git"), format!("gitdir: {}\n", own.display())).unwrap();
    std::fs::write(own.join("commondir"), format!("{}\n", shared.display())).unwrap();

    WorktreeWithItsGitDirectoryApart {
        shared: shared.canonicalize().unwrap(),
        own: own.canonicalize().unwrap(),
        root,
        _main: main,
        _apart: apart,
    }
}
