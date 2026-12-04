//! Repositories tests build, each in a directory removed when it drops. The crates that
//! depend on this one share them through the `test-util` feature.

use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use git2::build::CheckoutBuilder;
use git2::{Oid, Repository, Signature, Time};
use tempfile::TempDir;

use crate::status::{Change, ChangedFile};

/// A repository just initialised, with nothing committed.
///
/// # Panics
///
/// When the temporary directory or a write to it fails.
#[must_use]
pub fn fixture() -> (TempDir, Repository) {
    let dir = TempDir::new().unwrap();
    let repo = Repository::init(dir.path()).unwrap();

    (dir, repo)
}

/// Writes each `(name, Some(contents))`, removes each `(name, None)`, stages it all
/// and commits it on HEAD.
///
/// # Panics
///
/// When the temporary directory or a write to it fails.
pub fn commit_files(repo: &Repository, files: &[(&str, Option<&str>)]) {
    let signature = Signature::new("Fixture", "fixture@example.invalid", &Time::new(0, 0)).unwrap();

    commit_files_as(repo, files, &signature, "change");
}

/// Commits `files` as `commit_files` does, by `signature` and saying `message`.
///
/// # Panics
///
/// When the temporary directory or a write to it fails.
pub fn commit_files_as(
    repo: &Repository,
    files: &[(&str, Option<&str>)],
    signature: &Signature<'_>,
    message: &str,
) {
    let workdir = repo.workdir().unwrap();
    let mut index = repo.index().unwrap();
    for &(name, contents) in files {
        if let Some(contents) = contents {
            fs::write(workdir.join(name), contents).unwrap();
            index.add_path(Path::new(name)).unwrap();
        } else {
            fs::remove_file(workdir.join(name)).unwrap();
            index.remove_path(Path::new(name)).unwrap();
        }
    }
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let parent = repo.head().ok().and_then(|head| head.peel_to_commit().ok());
    let parents: Vec<&git2::Commit<'_>> = parent.iter().collect();

    repo.commit(Some("HEAD"), signature, signature, message, &tree, &parents)
        .unwrap();
}

/// The commit HEAD points at.
///
/// # Panics
///
/// When HEAD does not point at a commit.
#[must_use]
pub fn head_commit(repo: &Repository) -> Oid {
    repo.head().unwrap().peel_to_commit().unwrap().id()
}

/// Writes each `(name, contents)` and stages it.
///
/// # Panics
///
/// When the temporary directory or a write to it fails.
pub fn stage(repo: &Repository, files: &[(&str, &str)]) {
    let workdir = repo.workdir().unwrap();
    let mut index = repo.index().unwrap();
    for &(name, contents) in files {
        fs::write(workdir.join(name), contents).unwrap();
        index.add_path(Path::new(name)).unwrap();
    }
    index.write().unwrap();
}

/// Moves the file `from` to `to` in the working tree and stages the move.
///
/// # Panics
///
/// When the temporary directory or a write to it fails.
pub fn stage_move(repo: &Repository, from: &str, to: &str) {
    let workdir = repo.workdir().unwrap();
    fs::rename(workdir.join(from), workdir.join(to)).unwrap();
    let mut index = repo.index().unwrap();
    index.remove_path(Path::new(from)).unwrap();
    index.add_path(Path::new(to)).unwrap();
    index.write().unwrap();
}

/// Commits `name` holding `base`, then `ours` on HEAD and `theirs` on a commit beside
/// it, and merges that commit into HEAD, which leaves `name` conflicted.
///
/// # Panics
///
/// When the temporary directory or a write to it fails.
pub fn conflict(repo: &Repository, name: &str, [base, ours, theirs]: [&str; 3]) {
    commit_files(repo, &[(name, Some(base))]);
    let base = head_commit(repo);
    let branch = repo.head().unwrap().name().unwrap().to_owned();
    commit_files(repo, &[(name, Some(ours))]);

    repo.set_head_detached(base).unwrap();
    repo.checkout_head(Some(CheckoutBuilder::new().force()))
        .unwrap();
    commit_files(repo, &[(name, Some(theirs))]);
    let theirs = head_commit(repo);
    repo.set_head(&branch).unwrap();
    repo.checkout_head(Some(CheckoutBuilder::new().force()))
        .unwrap();

    let theirs = repo.find_annotated_commit(theirs).unwrap();
    repo.merge(&[&theirs], None, None).unwrap();
}

/// A file changed `change`, named by `path`, that no rename brought there.
#[must_use]
pub fn file(path: &str, change: Change) -> ChangedFile {
    ChangedFile {
        path: path.as_bytes().to_vec(),
        old_path: None,
        change,
    }
}

/// Swaps the file `name` for a directory of that name holding one file, `nested`.
///
/// # Panics
///
/// When the temporary directory or a write to it fails.
pub fn replace_with_a_directory(repo: &Repository, name: &str) {
    let item = repo.workdir().unwrap().join(name);
    fs::remove_file(&item).unwrap();
    fs::create_dir(&item).unwrap();
    fs::write(item.join("nested"), "new\n").unwrap();
}

/// Holds `path` at `mode` until it drops, then gives it back `restored`, so the fixture
/// can remove the directory whatever the test asserted.
#[cfg(unix)]
pub struct HeldMode<'a> {
    path: &'a Path,
    restored: u32,
}

#[cfg(unix)]
impl<'a> HeldMode<'a> {
    /// # Panics
    ///
    /// When the mode cannot be set.
    #[must_use]
    pub fn new(path: &'a Path, mode: u32, restored: u32) -> Self {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();

        Self { path, restored }
    }
}

#[cfg(unix)]
impl Drop for HeldMode<'_> {
    fn drop(&mut self) {
        fs::set_permissions(self.path, fs::Permissions::from_mode(self.restored)).unwrap();
    }
}
