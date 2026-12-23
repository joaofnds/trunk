//! Reading a file's bytes at a given revision, the sandbox that keeps those
//! reads inside the repository, and the one rule that says whether a
//! working-tree file is text at all.
//!
//! Committed revs (Head/Index/Commit) resolve through git2 against a tree or the
//! index, so they can only name objects the repo already contains. `WorkingTree`
//! is the one variant that touches the filesystem, and it is therefore the only
//! one that needs a guard: [`read_working_tree_file`] canonicalizes both the repo
//! root and the target before comparing them, which defeats `..` traversal and
//! symlinks that point outside the tree.
//!
//! The guard is private and every path into it runs through
//! [`read_file_at_inner`], so a caller cannot reach the filesystem read without
//! passing the check.
//!
//! This module is independent of Tauri, `RepoState`, and IPC. Its generic
//! working-tree reader uses `std::fs`; current-file reads use capability-based
//! directory handles so no path component is followed as a link. The adapter
//! half — resolving a repo path out of the open-repo map, decoding
//! `trunk-asset://` URLs, and the `#[tauri::command]` wrapper — lives in
//! `commands/markdown.rs`.

mod resolution_file;
mod rev_spec;
mod without_links;
mod working_tree_edit;
mod working_tree_file;

use crate::error::{Code, TrunkError};
use std::path::Path;

pub use resolution_file::ResolutionFile;
pub use rev_spec::RevSpec;
pub use without_links::{
    BoundedRead, read_tracked_working_tree_file, read_working_tree_bytes_without_links,
    read_working_tree_file_without_links, working_tree_diff_source,
};
pub use working_tree_edit::WorkingTreeEdit;
pub use working_tree_file::{WorkingTreeFile, is_binary, merge_text};

/// Read a file's raw bytes at `rev`.
///
/// Committed revs (Head/Index/Commit) read git blobs from a tree/index and are
/// inherently sandboxed; the working-tree case is the only one that touches the
/// filesystem, so it rejects any path escaping the repo root (canonicalized to defeat
/// `..` and symlink traversal).
///
/// # Errors
///
/// Returns `not_found` for the empty rev or a path absent at that revision,
/// `bare_repo` when a working-tree read has no working tree, `not_a_blob` when the path is not a file,
/// `path_escape` when a working-tree path resolves outside the repository root,
/// and `io_error` when a working-tree file will not resolve or read.
pub fn read_file_at_inner(
    repo: &git2::Repository,
    file_path: &str,
    rev: &RevSpec,
) -> Result<Vec<u8>, TrunkError> {
    match rev {
        RevSpec::WorkingTree => read_working_tree_file(repo, file_path),
        RevSpec::Index => read_index_blob(repo, file_path),
        RevSpec::Empty => Err(TrunkError::new(
            Code::NotFound,
            format!("no file at the empty rev: {file_path}"),
        )),
        RevSpec::Head => read_head_blob(repo, file_path),
        RevSpec::Commit { oid } => {
            let tree = repo.find_commit(oid.oid())?.tree()?;
            read_tree_blob(repo, &tree, file_path)
        }
    }
}

fn read_working_tree_file(repo: &git2::Repository, file_path: &str) -> Result<Vec<u8>, TrunkError> {
    let workdir = repo.workdir().ok_or_else(|| {
        TrunkError::new(Code::BareRepo, "cannot read working tree of a bare repo")
    })?;
    let root = workdir
        .canonicalize()
        .map_err(|e| TrunkError::new(Code::IoError, e.to_string()))?;
    let target = root.join(file_path).canonicalize().map_err(|e| {
        let code = if e.kind() == std::io::ErrorKind::NotFound {
            Code::NotFound
        } else {
            Code::IoError
        };
        TrunkError::new(code, format!("{file_path}: {e}"))
    })?;
    if !target.starts_with(&root) {
        return Err(TrunkError::new(
            Code::PathEscape,
            format!("path escapes repository root: {file_path}"),
        ));
    }
    std::fs::read(&target).map_err(|e| TrunkError::new(Code::IoError, e.to_string()))
}

fn read_head_blob(repo: &git2::Repository, file_path: &str) -> Result<Vec<u8>, TrunkError> {
    let head = repo.head().map_err(|error| match error.code() {
        git2::ErrorCode::UnbornBranch => TrunkError::new(
            Code::NotFound,
            format!("no commit yet, so nothing at HEAD: {file_path}"),
        ),
        _ => error.into(),
    })?;

    read_tree_blob(repo, &head.peel_to_tree()?, file_path)
}

fn read_index_blob(repo: &git2::Repository, file_path: &str) -> Result<Vec<u8>, TrunkError> {
    let index = repo.index()?;
    let entry = index
        .get_path(Path::new(file_path), 0)
        .ok_or_else(|| TrunkError::new(Code::NotFound, format!("not in index: {file_path}")))?;
    let blob = repo.find_blob(entry.id)?;
    Ok(blob.content().to_vec())
}

fn read_tree_blob(
    repo: &git2::Repository,
    tree: &git2::Tree,
    file_path: &str,
) -> Result<Vec<u8>, TrunkError> {
    let entry = tree
        .get_path(Path::new(file_path))
        .map_err(|_| TrunkError::new(Code::NotFound, format!("not in tree: {file_path}")))?;
    let obj = entry.to_object(repo)?;
    let blob = obj
        .as_blob()
        .ok_or_else(|| TrunkError::new(Code::NotABlob, format!("not a file: {file_path}")))?;
    Ok(blob.content().to_vec())
}

/// The one-file-at-three-revs fixture.
///
/// Lives here because it is a blob-reading fixture. The app's `commands/markdown.rs`
/// renderer tests share it through the `test-util` feature rather than keeping a
/// second copy in step with this one.
#[cfg(any(test, feature = "test-util"))]
pub mod test_repo;

#[cfg(test)]
mod tests;

#[cfg(all(test, unix))]
mod no_link_tests;
