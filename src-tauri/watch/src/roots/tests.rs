mod worktrees;

use git2::Repository;
use tempfile::TempDir;

use super::{root_forms, watched_paths};
use crate::git_dirs::GitDirs;
use worktrees::{committed, worktree_with_its_git_directory_apart};

#[test]
fn a_repository_is_watched_at_its_worktree_alone_when_git_lives_inside_it() {
    let (_dir, repo, root) = committed();

    let watched = watched_paths(&root, &GitDirs::of(&repo).unwrap()).unwrap();

    assert_eq!(watched, std::slice::from_ref(&root));
}

#[test]
fn a_repository_reached_through_a_symlink_is_watched_where_its_git_directory_resolves() {
    let (_dir, repo, root) = committed();
    let links = TempDir::new().unwrap();
    let link = links.path().join("link");
    std::os::unix::fs::symlink(&root, &link).unwrap();

    let watched = watched_paths(&link, &GitDirs::of(&repo).unwrap()).unwrap();

    assert_eq!(watched, [root]);
}

#[test]
fn a_linked_worktree_is_watched_with_the_git_directory_it_shares() {
    let (dir, repo, _) = committed();
    let linked_dir = TempDir::new().unwrap();
    let linked_root = linked_dir.path().join("linked");
    repo.worktree("linked", &linked_root, None).unwrap();
    let linked = Repository::open(&linked_root).unwrap();
    let common = dir.path().join(".git").canonicalize().unwrap();

    let watched = watched_paths(&linked_root, &GitDirs::of(&linked).unwrap()).unwrap();

    assert_eq!(watched, [linked_root.canonicalize().unwrap(), common]);
}

#[test]
fn a_worktree_whose_git_directory_lies_apart_is_watched_there_too() {
    let worktree = worktree_with_its_git_directory_apart();
    let root = &worktree.root;
    let repo = Repository::open(root).unwrap();

    let watched = watched_paths(root, &GitDirs::of(&repo).unwrap()).unwrap();

    assert_eq!(
        watched,
        [
            root.canonicalize().unwrap(),
            worktree.shared.clone(),
            worktree.own.clone()
        ]
    );
}

#[test]
fn a_worktree_gone_since_its_git_directories_resolved_is_not_watched() {
    let (_dir, repo, root) = committed();
    let git = GitDirs::of(&repo).unwrap();
    let elsewhere = TempDir::new().unwrap();
    let moved = elsewhere.path().join("moved");
    std::fs::rename(&root, &moved).unwrap();

    let watched = watched_paths(&root, &git);
    std::fs::rename(&moved, &root).unwrap();

    assert!(
        matches!(&watched, Err(error) if error.kind() == std::io::ErrorKind::NotFound),
        "{watched:?}"
    );
}

#[test]
fn a_path_through_a_symlink_has_its_canonical_form_too() {
    let dir = TempDir::new().unwrap();
    let real = dir.path().join("real");
    std::fs::create_dir(&real).unwrap();
    let link = dir.path().join("link");
    std::os::unix::fs::symlink(&real, &link).unwrap();

    assert_eq!(root_forms(&link), [link, real.canonicalize().unwrap()]);
}

#[test]
fn a_canonical_path_is_its_only_form() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().canonicalize().unwrap();

    assert_eq!(root_forms(&path), std::slice::from_ref(&path));
}
