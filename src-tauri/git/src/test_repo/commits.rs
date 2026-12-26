use std::fs;
use std::path::Path;

use git2::{Commit, ErrorCode, FileMode, Oid, Repository, Signature, Time};

/// Writes each `(name, Some(contents))`, removes each `(name, None)`, stages it all
/// and commits it on HEAD.
///
/// # Panics
///
/// When a write to the working tree or the repository fails.
pub fn commit_files(repo: &Repository, files: &[(&str, Option<&str>)]) {
    commit_files_as(repo, files, &by("Fixture", 0), "change");
}

/// # Panics
///
/// When a write to the working tree or the repository fails.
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

    commit_index(repo, signature, message);
}

/// Commits what is staged on HEAD.
///
/// # Panics
///
/// When HEAD will not read, or a write to the repository fails.
pub fn commit_index(repo: &Repository, signature: &Signature<'_>, message: &str) {
    let tree = repo.index().unwrap().write_tree().unwrap();
    let head = born_head(repo).map(|head| repo.find_commit(head).unwrap());
    let parents: Vec<&Commit<'_>> = head.iter().collect();

    repo.commit(
        Some("HEAD"),
        signature,
        signature,
        message,
        &repo.find_tree(tree).unwrap(),
        &parents,
    )
    .unwrap();
}

/// Writes a commit that changes `files` from its first parent, as `commit_files` reads
/// them, and leaves every ref, the index and the working tree as they are.
///
/// # Panics
///
/// When a parent is missing, or a write to the repository fails.
#[must_use]
pub fn commit_beside(
    repo: &Repository,
    parents: &[Oid],
    files: &[(&str, Option<&str>)],
    signature: &Signature<'_>,
    message: &str,
) -> Oid {
    let changed = parents
        .first()
        .map(|&parent| repo.find_commit(parent).unwrap().tree().unwrap());
    let mut tree = repo.treebuilder(changed.as_ref()).unwrap();
    for &(name, contents) in files {
        if let Some(contents) = contents {
            let blob = repo.blob(contents.as_bytes()).unwrap();
            tree.insert(name, blob, FileMode::Blob.into()).unwrap();
        } else {
            tree.remove(name).unwrap();
        }
    }

    commit_tree(repo, tree.write().unwrap(), parents, signature, message)
}

/// Writes a commit of `tree` and moves no ref to it.
///
/// # Panics
///
/// When `tree` or a parent is missing, or the write fails.
#[must_use]
pub fn commit_tree(
    repo: &Repository,
    tree: Oid,
    parents: &[Oid],
    signature: &Signature<'_>,
    message: &str,
) -> Oid {
    let parents: Vec<Commit<'_>> = parents
        .iter()
        .map(|&parent| repo.find_commit(parent).unwrap())
        .collect();

    repo.commit(
        None,
        signature,
        signature,
        message,
        &repo.find_tree(tree).unwrap(),
        &parents.iter().collect::<Vec<_>>(),
    )
    .unwrap()
}

/// # Panics
///
/// When `name` holds a character git refuses in a signature.
#[must_use]
pub fn by(name: &str, seconds: i64) -> Signature<'static> {
    Signature::new(
        name,
        &format!("{name}@example.invalid"),
        &Time::new(seconds, 0),
    )
    .unwrap()
}

pub(super) fn born_head(repo: &Repository) -> Option<Oid> {
    match repo.head() {
        Ok(head) => Some(head.peel_to_commit().unwrap().id()),
        Err(error) if error.code() == ErrorCode::UnbornBranch => None,
        Err(error) => panic!("HEAD is unreadable: {error}"),
    }
}

/// # Panics
///
/// When HEAD does not point at a commit.
#[must_use]
pub fn head_commit(repo: &Repository) -> Oid {
    repo.head().unwrap().peel_to_commit().unwrap().id()
}
