//! Repositories the crate's tests build, each in a directory removed when it drops.

use std::fs;
use std::path::Path;

use git2::build::CheckoutBuilder;
use git2::{Oid, Repository, Signature, Time};
use tempfile::TempDir;

pub fn fixture() -> (TempDir, Repository) {
    let dir = TempDir::new().unwrap();
    let repo = Repository::init(dir.path()).unwrap();

    (dir, repo)
}

/// Writes each `(name, Some(contents))`, removes each `(name, None)`, stages it all
/// and commits it on HEAD.
pub fn commit_files(repo: &Repository, files: &[(&str, Option<&str>)]) -> Oid {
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
    let signature = Signature::new("Fixture", "fixture@example.invalid", &Time::new(0, 0)).unwrap();
    let parent = repo.head().ok().and_then(|head| head.peel_to_commit().ok());
    let parents: Vec<&git2::Commit<'_>> = parent.iter().collect();

    repo.commit(
        Some("HEAD"),
        &signature,
        &signature,
        "change",
        &tree,
        &parents,
    )
    .unwrap()
}

/// Writes each `(name, contents)` and stages it.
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
pub fn conflict(repo: &Repository, name: &str, [base, ours, theirs]: [&str; 3]) {
    let base = commit_files(repo, &[(name, Some(base))]);
    let branch = repo.head().unwrap().name().unwrap().to_owned();
    commit_files(repo, &[(name, Some(ours))]);

    repo.set_head_detached(base).unwrap();
    repo.checkout_head(Some(CheckoutBuilder::new().force()))
        .unwrap();
    let theirs = commit_files(repo, &[(name, Some(theirs))]);
    repo.set_head(&branch).unwrap();
    repo.checkout_head(Some(CheckoutBuilder::new().force()))
        .unwrap();

    let theirs = repo.find_annotated_commit(theirs).unwrap();
    repo.merge(&[&theirs], None, None).unwrap();
}
