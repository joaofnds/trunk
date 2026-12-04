//! Repositories the tests build, each in a directory removed when it drops.

use std::fs;
use std::path::Path;

use git2::{Oid, Repository, Signature, Time};
use tempfile::TempDir;

pub fn signature() -> Signature<'static> {
    Signature::new(
        "Ada Lovelace",
        "ada@example.invalid",
        &Time::new(90_000, 60),
    )
    .unwrap()
}

pub fn fixture() -> (TempDir, Repository) {
    let dir = TempDir::new().unwrap();
    let repo = Repository::init(dir.path()).unwrap();

    (dir, repo)
}

/// Writes each `(name, Some(contents))`, removes each `(name, None)`, stages it all
/// and commits it on HEAD with `message`.
pub fn commit_files(repo: &Repository, files: &[(&str, Option<&str>)], message: &str) -> Oid {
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

    repo.commit(
        Some("HEAD"),
        &signature(),
        &signature(),
        message,
        &tree,
        &parents,
    )
    .unwrap()
}
