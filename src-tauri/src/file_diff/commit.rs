use trunk_git::commit_id::CommitId;
use trunk_git::diff::{DiffRequestOptions, commit_diff};
use trunk_git::error::TrunkError;
use trunk_git::git_path::GitPath;
use trunk_git::status::{ChangedFile, changed_files};

use super::FileDiff;
use super::current_file::build_current_file_diff;
use super::delta::diff_one_file;
use super::side_content::DiffSource;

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

/// `None` where the commit leaves the file alone.
///
/// # Errors
///
/// Returns the git error when the commit is missing or the diff will not build.
pub fn commit_file(
    repo: &git2::Repository,
    oid: CommitId,
    file_path: &GitPath,
    options: &DiffRequestOptions,
) -> Result<Option<FileDiff>, TrunkError> {
    let commit = repo.find_commit(oid.oid())?;
    let diff = commit_diff(repo, &commit, options)?;

    diff_one_file(&diff, repo, file_path, DiffSource::Commit, options)
}

/// A diff against the first parent can change no line of a text file, as a rename or a
/// mode change does.
///
/// A full-file read then holds every line of the file unchanged instead, so a version
/// always shows the file.
///
/// # Errors
///
/// Returns what [`commit_file`] returns, and the git error when the file's
/// content cannot be read.
pub fn file_version(
    repo: &git2::Repository,
    oid: CommitId,
    file_path: &GitPath,
    options: &DiffRequestOptions,
) -> Result<Option<FileDiff>, TrunkError> {
    let Some(mut file) = commit_file(repo, oid, file_path, options)? else {
        return Ok(None);
    };

    if !options.show_full_file || !file.hunks.is_empty() || file.is_binary {
        return Ok(Some(file));
    }

    let Some(id) = file.new_id else {
        return Ok(Some(file));
    };

    let blob = repo.find_blob(id.oid())?;
    // Only the lines are taken, and `file` keeps the ids its diff read.
    file.hunks = build_current_file_diff(file_path.into(), blob.content().to_vec(), None).hunks;

    Ok(Some(file))
}
