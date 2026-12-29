use crate::error::{Code, TrunkError};
use crate::git_path::GitPath;
use crate::head;
use crate::rev_spec::RevSpec;
use crate::tree_entry;
use crate::working_tree_file::read_working_tree_bytes_or_link;

/// Only the working tree touches the filesystem, so it alone refuses a path that leaves
/// the repository through `..` or a link.
///
/// # Errors
///
/// Returns `not_found` for the empty rev or a path absent at that revision,
/// `bare_repo` when a working-tree read has no working tree, `not_a_blob` when the path is not a file,
/// `path_escape` when a working-tree path resolves outside the repository root,
/// `io_error` when a working-tree file will not resolve or read, and the git error when
/// the index, a commit, a folder or a file's text will not read.
pub fn read_file_at(
    repo: &git2::Repository,
    file_path: &GitPath,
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

/// As [`read_file_at`], except that a link in the working tree reads as the path it
/// holds, which is how every other revision reads one.
///
/// # Errors
///
/// Those of [`read_file_at`], except that a working-tree path outside the repository or
/// through a linked folder returns `not_found`.
pub fn read_recorded_file_at(
    repo: &git2::Repository,
    file_path: &GitPath,
    rev: &RevSpec,
) -> Result<Vec<u8>, TrunkError> {
    match rev {
        RevSpec::WorkingTree => read_working_tree_bytes_or_link(repo, file_path),
        _ => read_file_at(repo, file_path, rev),
    }
}

fn read_working_tree_file(
    repo: &git2::Repository,
    file_path: &GitPath,
) -> Result<Vec<u8>, TrunkError> {
    let workdir = repo.workdir().ok_or_else(|| {
        TrunkError::new(Code::BareRepo, "cannot read working tree of a bare repo")
    })?;
    let root = workdir.canonicalize()?;
    let target = root
        .join(file_path.as_path()?)
        .canonicalize()
        .map_err(|error| {
            let code = if error.kind() == std::io::ErrorKind::NotFound {
                Code::NotFound
            } else {
                Code::IoError
            };
            TrunkError::new(code, format!("{file_path}: {error}"))
        })?;
    if !target.starts_with(&root) {
        return Err(TrunkError::new(
            Code::PathEscape,
            format!("path escapes repository root: {file_path}"),
        ));
    }

    Ok(std::fs::read(&target)?)
}

fn read_head_blob(repo: &git2::Repository, file_path: &GitPath) -> Result<Vec<u8>, TrunkError> {
    let tree = head::tree(repo)?.ok_or_else(|| {
        TrunkError::new(
            Code::NotFound,
            format!("no commit yet, so nothing at HEAD: {file_path}"),
        )
    })?;

    read_tree_blob(repo, &tree, file_path)
}

fn read_index_blob(repo: &git2::Repository, file_path: &GitPath) -> Result<Vec<u8>, TrunkError> {
    let index = repo.index()?;
    let entry = index
        .get_path(file_path.as_path()?, 0)
        .ok_or_else(|| TrunkError::new(Code::NotFound, format!("not in index: {file_path}")))?;
    let blob = repo.find_blob(entry.id)?;

    Ok(blob.content().to_vec())
}

fn read_tree_blob(
    repo: &git2::Repository,
    tree: &git2::Tree,
    file_path: &GitPath,
) -> Result<Vec<u8>, TrunkError> {
    let entry = tree_entry::at(tree, file_path.as_path()?)?
        .ok_or_else(|| TrunkError::new(Code::NotFound, format!("not in tree: {file_path}")))?;
    let object = entry.to_object(repo)?;
    let blob = object
        .as_blob()
        .ok_or_else(|| TrunkError::new(Code::NotABlob, format!("not a file: {file_path}")))?;

    Ok(blob.content().to_vec())
}

#[cfg(any(test, feature = "test-util"))]
pub mod test_repo;

#[cfg(test)]
mod tests;
