use std::collections::HashSet;
use std::path::Path;

use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::sparse_checkout;
use trunk_git::staging::stage_paths;

use super::on_repository;
use crate::git_path::GitPath;
use crate::state::{OpenRepos, RepoState};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn stage_file(
    activity: crate::activity::Activity,
    path: String,
    file_path: GitPath,
    state: State<'_, RepoState>,
) -> Result<(), TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        stage_file_inner(&path, &file_path, repos)
    })
    .await
}

/// Stage one path, recording a deletion when it is gone from the working tree.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `bare_repo` for a repository with no working tree, and the git error when
/// the index will not update.
pub fn stage_file_inner(
    path: &str,
    file_path: impl AsRef<[u8]>,
    state_map: &OpenRepos,
) -> Result<(), TrunkError> {
    stage_files_inner(path, &[file_path], state_map)
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn stage_files(
    activity: crate::activity::Activity,
    path: String,
    file_paths: Vec<GitPath>,
    state: State<'_, RepoState>,
) -> Result<(), TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        stage_files_inner(&path, &file_paths, repos)
    })
    .await
}

/// Stage several paths in one index write. An empty list is a no-op.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `bare_repo` for a repository with no working tree, and the git error when
/// the index will not update.
pub fn stage_files_inner(
    path: &str,
    file_paths: &[impl AsRef<[u8]>],
    state_map: &OpenRepos,
) -> Result<(), TrunkError> {
    if file_paths.is_empty() {
        return Ok(());
    }
    state_map.hold_for_writing(path, |repo| stage_paths(repo, file_paths))
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn stage_all(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<(), TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        stage_all_inner(&path, repos)
    })
    .await
}

/// Stage every change in the working tree, untracked files included.
///
/// A conflicted file stays conflicted: marking one resolved is its own step, which checks
/// the file for conflict markers first. A file a sparse checkout leaves out stays staged as
/// it was.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when the index
/// will not update.
pub fn stage_all_inner(path: &str, state_map: &OpenRepos) -> Result<(), TrunkError> {
    state_map.hold_for_writing(path, |repo| {
        let mut index = repo.index()?;
        let conflicted = conflicted_paths(&index)?;
        let left_out = sparse_checkout::left_out(&index);
        let mut skip = |file: &Path, _: &[u8]| {
            let file = file.as_os_str().as_encoded_bytes();
            i32::from(conflicted.contains(file) || left_out.contains(file))
        };
        index.add_all(
            std::iter::once(&"*"),
            git2::IndexAddOption::DEFAULT,
            Some(&mut skip),
        )?;
        index.write()?;
        Ok(())
    })
}

/// Every path the index holds a conflict for, whichever side names it.
fn conflicted_paths(index: &git2::Index) -> Result<HashSet<Vec<u8>>, TrunkError> {
    let mut paths = HashSet::new();
    for conflict in index.conflicts()? {
        let conflict = conflict?;
        for entry in [conflict.ancestor, conflict.our, conflict.their]
            .into_iter()
            .flatten()
        {
            paths.insert(entry.path);
        }
    }

    Ok(paths)
}
