use trunk_git::test_repo::{TestRepository, fixture};

use crate::git_dirs::{GitDirs, PathKind};

pub(super) fn kind_in_git_dir(relative: &str) -> Option<PathKind> {
    let (_dir, repo) = fixture();
    let dirs = GitDirs::of(&repo).unwrap();

    dirs.classify(&repo.path().canonicalize().unwrap().join(relative))
}

pub(super) fn linked_worktree() -> (TestRepository, git2::Repository) {
    let main = TestRepository::builder()
        .with_file("a.txt", "a\n")
        .with_commit("change")
        .with_branch("linked")
        .build();
    let path = main.add_linked_worktree("linked", "linked");

    (main, git2::Repository::open(path).unwrap())
}

pub(super) fn kind_in_common_dir_of_a_linked_worktree(relative: &str) -> Option<PathKind> {
    let (_main, linked) = linked_worktree();
    let dirs = GitDirs::of(&linked).unwrap();

    dirs.classify(&linked.commondir().canonicalize().unwrap().join(relative))
}
