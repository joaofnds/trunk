use trunk_git::commit_id::CommitId;
use trunk_git::diff::{DiffRequestOptions, commit_diff};
use trunk_git::error::{Code, TrunkError};
use trunk_git::status::{ChangedFile, changed_files};

use super::FileDiff;
use super::current_file::build_current_file_diff;
use super::delta::{DiffSource, diff_one_file};

/// The files a commit changes against its first parent, sorted by path.
///
/// # Errors
///
/// Returns the git error when the commit is missing or the diff will not build.
pub fn commit_files(
    repo: &git2::Repository,
    oid: CommitId,
) -> Result<Vec<ChangedFile>, TrunkError> {
    let commit = repo.find_commit(oid.oid())?;
    let diff = commit_diff(repo, &commit, &DiffRequestOptions::default())?;

    Ok(changed_files(&diff))
}

/// One file's diff within a commit, or `None` where the commit leaves the file alone.
///
/// # Errors
///
/// Returns the git error when the commit is missing or the diff will not build.
pub fn commit_file(
    repo: &git2::Repository,
    oid: CommitId,
    file_path: impl AsRef<[u8]>,
    options: &DiffRequestOptions,
) -> Result<Option<FileDiff>, TrunkError> {
    let commit = repo.find_commit(oid.oid())?;
    let diff = commit_diff(repo, &commit, options)?;

    diff_one_file(&diff, repo, file_path.as_ref(), DiffSource::Commit)
}

/// One file as a commit left it, so a version always shows the file.
///
/// It is the commit's diff of the file against its first parent. Where a
/// full-file read finds that diff changes no line of a text file the commit
/// kept, as a rename or a mode change does, it holds every line of the file
/// unchanged instead.
///
/// # Errors
///
/// Returns what [`commit_file`] returns, and the git error when the file's
/// content cannot be read.
pub fn file_version(
    repo: &git2::Repository,
    oid: CommitId,
    file_path: impl AsRef<[u8]>,
    options: &DiffRequestOptions,
) -> Result<Option<FileDiff>, TrunkError> {
    let Some(mut file) = commit_file(repo, oid, file_path, options)? else {
        return Ok(None);
    };

    if !options.show_full_file || !file.hunks.is_empty() || file.is_binary {
        return Ok(Some(file));
    }

    let Some(id) = file.new_id.as_deref() else {
        return Ok(Some(file));
    };

    let id =
        git2::Oid::from_str(id).map_err(|e| TrunkError::new(Code::InvalidOid, e.to_string()))?;
    let blob = repo.find_blob(id)?;
    // Only the lines are taken, and `file` keeps the ids its diff read.
    file.hunks = build_current_file_diff(&file.path, blob.content().to_vec(), None).hunks;

    Ok(Some(file))
}
