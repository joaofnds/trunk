//! Every file git would commit from the working tree as it stands, tracked or untracked.

use std::path::Path;
use trunk_git::error::TrunkError;
use trunk_git::git_path::{git_path, index_name};
use trunk_git::sparse_checkout;
use trunk_git::working_tree_diff::index_to_working_tree;

/// The tree the working files make, written to the repository's object database.
///
/// # Errors
///
/// Returns the git error when the index will not read, or a file or the tree will not
/// write.
pub fn write_tree(repo: &git2::Repository) -> Result<git2::Oid, TrunkError> {
    let capture = git2::Repository::open(repo.path())?;

    Ok(index_of(&capture)?.write_tree()?)
}

/// The index the working files make, which writes nothing to the repository and leaves
/// the times of its objects alone.
///
/// # Errors
///
/// Returns the git error when the repository or its index will not read.
pub fn in_memory(repo_path: &Path) -> Result<git2::Index, TrunkError> {
    let capture = git2::Repository::open(repo_path)?;

    // The database on disk stays out, since libgit2 touches the file of an object it is
    // asked to write a second time.
    let objects = git2::Odb::new()?;
    let _memory = objects.add_new_mempack_backend(1_000)?;
    capture.set_odb(&objects)?;

    index_of(&capture)
}

/// Starts from the index on disk, which records each file's size and times, so only the
/// files that changed since are read. The result is never written back.
///
/// `Index::add_all` would also read what each changed file held before, which the
/// in-memory database does not have.
fn index_of(capture: &git2::Repository) -> Result<git2::Index, TrunkError> {
    let mut index = capture.index()?;

    let mut options = git2::DiffOptions::new();
    options
        .include_typechange(true)
        .include_untracked(true)
        .recurse_untracked_dirs(true);
    let changes = index_to_working_tree(capture, &mut options)?;

    for change in changes.deltas() {
        let file = change.new_file();
        let path = git_path(file.path_bytes().unwrap_or_default())?;
        if file.exists() {
            add(&mut index, path)?;
        } else if !sparse_checkout::leaves_out(&index, path) {
            index.remove_path(path)?;
        }
    }

    Ok(index)
}

/// A repository nested in this one is added as the commit it is at, and git can add none
/// that has no commit yet.
fn add(index: &mut git2::Index, path: &Path) -> Result<(), TrunkError> {
    match index.add_path(index_name(path)) {
        Err(error) if error.code() == git2::ErrorCode::UnbornBranch => Ok(()),
        added => Ok(added?),
    }
}
