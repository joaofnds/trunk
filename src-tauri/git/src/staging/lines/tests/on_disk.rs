use std::fs;
use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use git2::Repository;

use crate::index_entry::index_entry;

pub(super) fn staged_bytes(repo: &Repository, path: &str) -> Vec<u8> {
    let mut index = repo.index().unwrap();
    index.read(true).unwrap();
    let entry = index.get_path(Path::new(path), 0).unwrap();

    repo.find_blob(entry.id).unwrap().content().to_vec()
}

pub(super) fn staged_text(repo: &Repository, path: &str) -> String {
    String::from_utf8(staged_bytes(repo, path)).unwrap()
}

pub(super) fn staged_mode(repo: &Repository, path: &str) -> String {
    let mut index = repo.index().unwrap();
    index.read(true).unwrap();

    format!("{:o}", index.get_path(Path::new(path), 0).unwrap().mode)
}

pub(super) const EXECUTABLE: &str = "100755";

pub(super) fn index_paths(repo: &Repository) -> Vec<String> {
    let mut index = repo.index().unwrap();
    index.read(true).unwrap();

    index
        .iter()
        .map(|entry| String::from_utf8(entry.path).unwrap())
        .collect()
}

pub(super) fn write_executable(workdir: &Path, name: &str, contents: &str) {
    fs::write(workdir.join(name), contents).unwrap();
    fs::set_permissions(workdir.join(name), Permissions::from_mode(0o755)).unwrap();
}

pub(super) fn mark_intent_to_add(repo: &Repository, name: &str) {
    let mut entry = index_entry(name.as_bytes(), repo.blob(b"").unwrap(), 0o100_644);
    entry.flags_extended |= INTENT_TO_ADD;
    let mut index = repo.index().unwrap();
    index.add(&entry).unwrap();
    index.write().unwrap();
}

/// `GIT_INDEX_ENTRY_INTENT_TO_ADD`, in libgit2's `index.h`.
const INTENT_TO_ADD: u16 = 1 << 13;
