use tauri::State;
use trunk_git::commit::Commit;
use trunk_git::diff::{DiffRequestOptions, commit_diff};
use trunk_git::error::TrunkError;

use super::current_file::build_current_file_diff;
use super::file_diff::{DiffSource, diff_one_file, file_metadata_list};
use crate::state::{OpenRepos, RepoState};
use crate::types::{CommitDetail, FileDiff, GitPath};

/// The files a commit touched, metadata only.
///
/// Returns path, status and `is_binary` per file, with no hunks, lines or spans.
/// Backs the commit detail sidebar file list.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `invalid_oid` when the oid will not parse, and the git error when
/// the commit is missing or the diff will not build.
pub fn list_commit_files_inner(
    path: &str,
    oid: &str,
    state_map: &OpenRepos,
) -> Result<Vec<FileDiff>, TrunkError> {
    let repo = state_map.open(path)?;
    let oid =
        git2::Oid::from_str(oid).map_err(|e| TrunkError::new("invalid_oid", e.to_string()))?;
    let commit = repo.find_commit(oid)?;
    let diff = commit_diff(&repo, &commit, &DiffRequestOptions::default())?;
    Ok(file_metadata_list(&diff))
}

/// One file's diff within a commit.
///
/// Backs clicking a file in the commit detail view.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `invalid_oid` when the oid will not parse, and the git error when
/// the commit is missing or the diff will not build.
pub fn diff_commit_file_inner(
    path: &str,
    oid: &str,
    file_path: impl AsRef<[u8]>,
    state_map: &OpenRepos,
    options: &DiffRequestOptions,
) -> Result<Vec<FileDiff>, TrunkError> {
    let repo = state_map.open(path)?;
    let oid =
        git2::Oid::from_str(oid).map_err(|e| TrunkError::new("invalid_oid", e.to_string()))?;
    let commit = repo.find_commit(oid)?;
    let diff = commit_diff(&repo, &commit, options)?;
    diff_one_file(&diff, &repo, file_path.as_ref(), DiffSource::Commit)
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
/// Returns what [`diff_commit_file_inner`] returns, and the git error when the
/// file's content cannot be read.
pub fn file_version_inner(
    path: &str,
    oid: &str,
    file_path: impl AsRef<[u8]>,
    state_map: &OpenRepos,
    options: &DiffRequestOptions,
) -> Result<Vec<FileDiff>, TrunkError> {
    let mut files = diff_commit_file_inner(path, oid, file_path, state_map, options)?;
    let Some(file) = files.first_mut() else {
        return Ok(files);
    };
    if !options.show_full_file || !file.hunks.is_empty() || file.is_binary {
        return Ok(files);
    }
    let Some(id) = file.new_id.as_deref() else {
        return Ok(files);
    };

    let repo = state_map.open(path)?;
    let id = git2::Oid::from_str(id).map_err(|e| TrunkError::new("invalid_oid", e.to_string()))?;
    let blob = repo.find_blob(id)?;
    // Only the lines are taken, and `file` keeps the ids its diff read.
    file.hunks = build_current_file_diff(&file.path, blob.content().to_vec(), None).hunks;
    Ok(files)
}

/// One commit's metadata: its oids, its message, its author and committer, and
/// its parents. The files it touched come from `list_commit_files_inner`.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `invalid_oid` when
/// the oid will not parse, and the git error when the commit is missing.
pub fn get_commit_detail_inner(
    path: &str,
    oid: &str,
    state_map: &OpenRepos,
) -> Result<CommitDetail, TrunkError> {
    let mut repo = state_map.open(path)?;
    let oid =
        git2::Oid::from_str(oid).map_err(|e| TrunkError::new("invalid_oid", e.to_string()))?;
    let commit = Commit::of(&repo.find_commit(oid)?);
    let is_stash = trunk_git::repository::stash_position(&mut repo, oid)?.is_some();
    let oid = commit.oid.to_string();

    Ok(CommitDetail {
        short_oid: oid[..7].to_owned(),
        oid,
        summary: commit.summary,
        body: commit.body,
        message: commit.message,
        author_name: commit.author.name,
        author_email: commit.author.email,
        author_timestamp: commit.author.time,
        committer_name: commit.committer.name,
        committer_email: commit.committer.email,
        committer_timestamp: commit.committer.time,
        parent_oids: commit.parents.iter().map(ToString::to_string).collect(),
        is_stash,
    })
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn list_commit_files(
    activity: crate::activity::Activity,
    path: String,
    oid: String,
    state: State<'_, RepoState>,
) -> Result<Vec<FileDiff>, String> {
    let state_map = state.snapshot();
    activity
        .spawn_blocking(move || list_commit_files_inner(&path, &oid, &state_map))
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn diff_commit_file(
    activity: crate::activity::Activity,
    path: String,
    oid: String,
    file_path: GitPath,
    options: DiffRequestOptions,
    state: State<'_, RepoState>,
) -> Result<Vec<FileDiff>, String> {
    let state_map = state.snapshot();
    activity
        .spawn_blocking(move || {
            diff_commit_file_inner(&path, &oid, &file_path, &state_map, &options)
        })
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn file_version(
    activity: crate::activity::Activity,
    path: String,
    oid: String,
    file_path: GitPath,
    options: DiffRequestOptions,
    state: State<'_, RepoState>,
) -> Result<Vec<FileDiff>, String> {
    let state_map = state.snapshot();
    activity
        .spawn_blocking(move || file_version_inner(&path, &oid, &file_path, &state_map, &options))
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn get_commit_detail(
    activity: crate::activity::Activity,
    path: String,
    oid: String,
    state: State<'_, RepoState>,
) -> Result<CommitDetail, String> {
    let state_map = state.snapshot();
    activity
        .spawn_blocking(move || get_commit_detail_inner(&path, &oid, &state_map))
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}
