use super::on_repository;
use tauri::State;
use trunk_git::diff::DiffRequestOptions;
use trunk_git::error::{Code, TrunkError};
use trunk_git::renames::{Sides, paired_diff};

use super::file_diff::{DiffSource, diff_one_file, file_metadata_list};
use crate::state::{OpenRepos, RepoState};
use crate::types::{DiffStat, FileDiff, GitPath};

/// Resolve a commit OID to its tree for a compare side; `None` is the empty
/// tree, which the range gesture needs when its oldest commit is a root.
fn compare_tree<'r>(
    repo: &'r git2::Repository,
    oid: Option<&str>,
) -> Result<Option<git2::Tree<'r>>, TrunkError> {
    let Some(oid) = oid else { return Ok(None) };
    let oid =
        git2::Oid::from_str(oid).map_err(|e| TrunkError::new(Code::InvalidOid, e.to_string()))?;
    Ok(Some(repo.find_commit(oid)?.tree()?))
}

fn compare_diff<'r>(
    repo: &'r git2::Repository,
    base_oid: Option<&str>,
    target_oid: &str,
    options: &DiffRequestOptions,
) -> Result<git2::Diff<'r>, TrunkError> {
    let base_tree = compare_tree(repo, base_oid)?;
    let target_tree = compare_tree(repo, Some(target_oid))?;

    paired_diff(
        repo,
        Sides::Trees {
            old: base_tree.as_ref(),
            new: target_tree.as_ref(),
        },
        options,
    )
}

/// Lightweight Base → Target file listing.
///
/// Two-tree diff with no ancestry requirement — unlike a review range, any pair of
/// commits compares. Metadata only, like `list_commit_files_inner`.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `invalid_oid` when the oid will not parse, and the git error when
/// either commit is missing or the diff will not build.
pub fn list_compare_files_inner(
    path: &str,
    base_oid: Option<&str>,
    target_oid: &str,
    state_map: &OpenRepos,
) -> Result<Vec<FileDiff>, TrunkError> {
    let repo = state_map.open(path)?;
    let diff = compare_diff(&repo, base_oid, target_oid, &DiffRequestOptions::default())?;
    Ok(file_metadata_list(&diff))
}

/// One file's diff between any two commits.
///
/// Backs clicking a file in the compare view.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `invalid_oid` when the oid will not parse, and the git error when
/// either commit is missing or the diff will not build.
pub fn diff_compare_file_inner(
    path: &str,
    base_oid: Option<&str>,
    target_oid: &str,
    file_path: impl AsRef<[u8]>,
    state_map: &OpenRepos,
    options: &DiffRequestOptions,
) -> Result<Vec<FileDiff>, TrunkError> {
    let repo = state_map.open(path)?;
    let diff = compare_diff(&repo, base_oid, target_oid, options)?;
    diff_one_file(&diff, &repo, file_path.as_ref(), DiffSource::Commit)
}

/// Insertions, deletions and file count between any two commits.
///
/// Uses the cheap `Diff::stats()` path, mirroring `history::commit_stat_from_repo`:
/// renames collapsed, no line walking.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `invalid_oid` when the oid will not parse, and the git error when
/// either commit is missing or the diff will not build.
pub fn compare_stat_inner(
    path: &str,
    base_oid: Option<&str>,
    target_oid: &str,
    state_map: &OpenRepos,
) -> Result<DiffStat, TrunkError> {
    let repo = state_map.open(path)?;
    let diff = compare_diff(&repo, base_oid, target_oid, &DiffRequestOptions::default())?;
    let stats = diff.stats()?;
    Ok(DiffStat {
        insertions: stats.insertions(),
        deletions: stats.deletions(),
        files_changed: stats.files_changed(),
    })
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn list_compare_files(
    activity: crate::activity::Activity,
    path: String,
    base_oid: Option<String>,
    target_oid: String,
    state: State<'_, RepoState>,
) -> Result<Vec<FileDiff>, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        list_compare_files_inner(&path, base_oid.as_deref(), &target_oid, repos)
    })
    .await
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn diff_compare_file(
    activity: crate::activity::Activity,
    path: String,
    base_oid: Option<String>,
    target_oid: String,
    file_path: GitPath,
    options: DiffRequestOptions,
    state: State<'_, RepoState>,
) -> Result<Vec<FileDiff>, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        diff_compare_file_inner(
            &path,
            base_oid.as_deref(),
            &target_oid,
            &file_path,
            repos,
            &options,
        )
    })
    .await
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn compare_stat(
    activity: crate::activity::Activity,
    path: String,
    base_oid: Option<String>,
    target_oid: String,
    state: State<'_, RepoState>,
) -> Result<DiffStat, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        compare_stat_inner(&path, base_oid.as_deref(), &target_oid, repos)
    })
    .await
}
