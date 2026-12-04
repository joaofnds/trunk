//! The paths a watch of a worktree registers, and the forms its reports name the
//! worktree by.

use std::io;
use std::path::{Path, PathBuf};

use crate::git_dirs::GitDirs;

/// The paths to watch for the worktree at `root`: the worktree, and its git directories
/// where they lie outside it.
///
/// # Errors
///
/// Returns the system's error when the worktree's path no longer resolves.
pub fn watched_paths(root: &Path, git: &GitDirs) -> io::Result<Vec<PathBuf>> {
    let mut paths = vec![root.to_owned()];

    let canonical_root = root.canonicalize()?;
    if !git.common().starts_with(&canonical_root) {
        paths.push(git.common().to_owned());
    }
    if !git.private().starts_with(&canonical_root) && !git.private().starts_with(git.common()) {
        paths.push(git.private().to_owned());
    }

    Ok(paths)
}

/// The forms of `path` a reported event may carry: the path itself, and its canonical
/// form when resolving symlinks yields a different one, as notify reports through them.
#[must_use]
pub fn root_forms(path: &Path) -> Vec<PathBuf> {
    let mut forms = vec![path.to_owned()];

    if let Ok(canonical) = path.canonicalize()
        && canonical != path
    {
        forms.push(canonical);
    }

    forms
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use git2::Repository;
    use tempfile::TempDir;

    use super::{root_forms, watched_paths};
    use crate::git_dirs::GitDirs;
    use trunk_git::test_repo::{commit_files, fixture};

    /// A repository with one commit, and its worktree's canonical path.
    fn committed() -> (TempDir, Repository, PathBuf) {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a.txt", Some("a\n"))]);
        let root = dir.path().canonicalize().unwrap();

        (dir, repo, root)
    }

    #[test]
    fn a_repository_is_watched_at_its_worktree_alone_when_git_lives_inside_it() {
        let (_dir, repo, root) = committed();

        let watched = watched_paths(&root, &GitDirs::of(&repo).unwrap()).unwrap();

        assert_eq!(watched, std::slice::from_ref(&root));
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

        assert_eq!(watched, [linked_root, common]);
    }

    /// A linked worktree whose private git directory was moved away from the shared one
    /// and pointed at by hand, with the directories that hold it, its worktree's path,
    /// and the canonical paths of its shared and private git directories.
    fn worktree_with_its_git_directory_apart() -> (TempDir, TempDir, PathBuf, PathBuf, PathBuf) {
        let (dir, repo, _) = committed();
        let apart = TempDir::new().unwrap();
        let root = apart.path().join("linked");
        repo.worktree("linked", &root, None).unwrap();
        let common = dir.path().join(".git");
        let private = apart.path().join("private");
        std::fs::rename(common.join("worktrees/linked"), &private).unwrap();
        std::fs::write(
            root.join(".git"),
            format!("gitdir: {}\n", private.display()),
        )
        .unwrap();
        std::fs::write(private.join("commondir"), format!("{}\n", common.display())).unwrap();

        let (common, private) = (
            common.canonicalize().unwrap(),
            private.canonicalize().unwrap(),
        );
        (dir, apart, root, common, private)
    }

    #[test]
    fn a_worktree_whose_git_directory_lies_apart_is_watched_there_too() {
        let (_dir, _apart, root, common, private) = worktree_with_its_git_directory_apart();
        let repo = Repository::open(&root).unwrap();

        let watched = watched_paths(&root, &GitDirs::of(&repo).unwrap()).unwrap();

        assert_eq!(watched, [root, common, private]);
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
}
