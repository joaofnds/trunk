use super::on_repository;
use tauri::State;
use trunk_git::commit::Commit;
use trunk_git::commit_id::CommitId;
use trunk_git::diff::{DiffRequestOptions, commit_diff};
use trunk_git::error::{Code, TrunkError};

use super::current_file::build_current_file_diff;
use super::file_diff::{DiffSource, diff_one_file, file_metadata_list};
use crate::file_diff::FileDiff;
use crate::git_path::GitPath;
use crate::state::{OpenRepos, RepoState};
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Serialize, Clone, TS)]
pub struct CommitDetail {
    pub oid: String,
    pub short_oid: String,
    pub summary: String,
    pub body: Option<String>,
    /// The whole message as written, which `summary` and `body` reshape for display.
    pub message: String,
    pub author_name: String,
    pub author_email: String,
    pub author_timestamp: i64,
    pub committer_name: String,
    pub committer_email: String,
    pub committer_timestamp: i64,
    pub parent_oids: Vec<String>,
    /// The commit is a stash entry, whose own commits record who stashed the changes
    /// and when rather than who wrote them.
    pub is_stash: bool,
}

/// The files a commit touched, metadata only.
///
/// Returns path, status and `is_binary` per file, with no hunks, lines or spans.
/// Backs the commit detail sidebar file list.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when
/// the commit is missing or the diff will not build.
pub fn list_commit_files_inner(
    path: &str,
    oid: CommitId,
    state_map: &OpenRepos,
) -> Result<Vec<FileDiff>, TrunkError> {
    let repo = state_map.open(path)?;
    let commit = repo.find_commit(oid.oid())?;
    let diff = commit_diff(&repo, &commit, &DiffRequestOptions::default())?;
    Ok(file_metadata_list(&diff))
}

/// One file's diff within a commit.
///
/// Backs clicking a file in the commit detail view.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when
/// the commit is missing or the diff will not build.
pub fn diff_commit_file_inner(
    path: &str,
    oid: CommitId,
    file_path: impl AsRef<[u8]>,
    state_map: &OpenRepos,
    options: &DiffRequestOptions,
) -> Result<Vec<FileDiff>, TrunkError> {
    let repo = state_map.open(path)?;
    let commit = repo.find_commit(oid.oid())?;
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
    oid: CommitId,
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
    let id =
        git2::Oid::from_str(id).map_err(|e| TrunkError::new(Code::InvalidOid, e.to_string()))?;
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
/// Returns `not_open` when `path` names no open repository, and the git error
/// when the commit is missing.
pub fn get_commit_detail_inner(
    path: &str,
    oid: CommitId,
    state_map: &OpenRepos,
) -> Result<CommitDetail, TrunkError> {
    let mut repo = state_map.open(path)?;
    let commit = Commit::of(&repo.find_commit(oid.oid())?);
    let is_stash = trunk_git::stash::position(&mut repo, oid)?.is_some();

    Ok(CommitDetail {
        short_oid: oid.short(),
        oid: oid.to_string(),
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
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn list_commit_files(
    activity: crate::activity::Activity,
    path: String,
    oid: CommitId,
    state: State<'_, RepoState>,
) -> Result<Vec<FileDiff>, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        list_commit_files_inner(&path, oid, repos)
    })
    .await
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn diff_commit_file(
    activity: crate::activity::Activity,
    path: String,
    oid: CommitId,
    file_path: GitPath,
    options: DiffRequestOptions,
    state: State<'_, RepoState>,
) -> Result<Vec<FileDiff>, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        diff_commit_file_inner(&path, oid, &file_path, repos, &options)
    })
    .await
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn file_version(
    activity: crate::activity::Activity,
    path: String,
    oid: CommitId,
    file_path: GitPath,
    options: DiffRequestOptions,
    state: State<'_, RepoState>,
) -> Result<Vec<FileDiff>, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        file_version_inner(&path, oid, &file_path, repos, &options)
    })
    .await
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn get_commit_detail(
    activity: crate::activity::Activity,
    path: String,
    oid: CommitId,
    state: State<'_, RepoState>,
) -> Result<CommitDetail, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        get_commit_detail_inner(&path, oid, repos)
    })
    .await
}
