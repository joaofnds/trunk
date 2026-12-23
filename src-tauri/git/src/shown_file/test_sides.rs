//! Repositories a shown file's versions come from, and what the versions' lines say.

use std::fs;
#[cfg(unix)]
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use git2::build::CheckoutBuilder;
use git2::{Oid, Repository, Signature, Time};

use super::{ShownFile, version_of};
use crate::history_start::HistoryStart;
use crate::index_entry::index_entry;
use crate::line_origin::{LineOrigin, OriginOptions, Refusal, UncommittedChange, line_origins};
use crate::test_repo::{commit_files, head_commit};

pub(crate) const EXACT: OriginOptions = OriginOptions {
    ignore_whitespace: false,
};
pub(crate) const UNSTAGED: LineOrigin = LineOrigin::Written(UncommittedChange::Unstaged);
pub(crate) const STAGED: LineOrigin = LineOrigin::Written(UncommittedChange::Staged);
pub(crate) const UNTRACKED: LineOrigin = LineOrigin::Written(UncommittedChange::Untracked);

pub(crate) fn origins(repo: &Repository, shown: ShownFile, path: &str) -> Vec<LineOrigin> {
    let version = version_of(repo, shown, path).unwrap().unwrap();
    line_origins(&version, EXACT).unwrap().iter().collect()
}

pub(crate) fn refusal(repo: &Repository, shown: ShownFile, path: &str) -> Refusal {
    version_of(repo, shown, path).unwrap().unwrap_err()
}

pub(crate) fn held(commit: Oid, path: &str, line: u32) -> LineOrigin {
    LineOrigin::Held {
        start: HistoryStart::new(commit, path),
        line,
    }
}

pub(crate) fn write(repo: &Repository, path: &str, contents: &[u8]) {
    fs::write(repo.workdir().unwrap().join(path), contents).unwrap();
}

pub(crate) fn signature() -> Signature<'static> {
    Signature::new("Fixture", "fixture@example.invalid", &Time::new(0, 0)).unwrap()
}

/// A commit on HEAD's parent line that no ref names, holding `files` over HEAD's tree.
pub(crate) fn commit_beside_head(repo: &Repository, files: &[(&str, &str)]) -> Oid {
    let head = repo.find_commit(head_commit(repo)).unwrap();
    let mut tree = repo.treebuilder(Some(&head.tree().unwrap())).unwrap();
    for &(name, contents) in files {
        let blob = repo.blob(contents.as_bytes()).unwrap();
        tree.insert(name, blob, 0o100_644).unwrap();
    }
    let tree = repo.find_tree(tree.write().unwrap()).unwrap();
    repo.commit(None, &signature(), &signature(), "beside", &tree, &[&head])
        .unwrap()
}

pub(crate) fn link_tree(repo: &Repository, name: &str, target: &str) -> Oid {
    let head = repo.find_commit(head_commit(repo)).unwrap();
    let mut tree = repo.treebuilder(Some(&head.tree().unwrap())).unwrap();
    tree.insert(name, repo.blob(target.as_bytes()).unwrap(), 0o120_000)
        .unwrap();
    let tree = repo.find_tree(tree.write().unwrap()).unwrap();
    repo.commit(
        Some("HEAD"),
        &signature(),
        &signature(),
        "link",
        &tree,
        &[&head],
    )
    .unwrap()
}

pub(crate) fn stage_entry(repo: &Repository, path: &[u8], id: Oid, mode: u32) {
    let mut index = repo.index().unwrap();
    index.add(&index_entry(path, id, mode)).unwrap();
    index.write().unwrap();
}

/// Commits `caf\xe9.txt`, a Latin-1 name, and stages its rename to `cafe.txt`,
/// answering the commit.
#[cfg(unix)]
pub(crate) fn staged_rename_from_latin1(repo: &Repository) -> Oid {
    commit_files(repo, &[("other", Some("x\n"))]);
    let blob = repo.blob(b"a\nb\n").unwrap();
    stage_entry(repo, b"caf\xe9.txt", blob, 0o100_644);
    let tree = repo
        .find_tree(repo.index().unwrap().write_tree().unwrap())
        .unwrap();
    let parent = repo.find_commit(head_commit(repo)).unwrap();
    let commit = repo
        .commit(
            Some("HEAD"),
            &signature(),
            &signature(),
            "latin-1",
            &tree,
            &[&parent],
        )
        .unwrap();
    let mut index = repo.index().unwrap();
    index
        .remove_path(Path::new(std::ffi::OsStr::from_bytes(b"caf\xe9.txt")))
        .unwrap();
    index.write().unwrap();
    stage_entry(repo, b"cafe.txt", blob, 0o100_644);
    commit
}

pub(crate) fn merge(repo: &Repository, theirs: Oid) {
    let theirs = repo.find_annotated_commit(theirs).unwrap();
    repo.merge(&[&theirs], None, Some(CheckoutBuilder::new().force()))
        .unwrap();
}
