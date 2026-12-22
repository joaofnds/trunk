use tauri::State;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::state::{OpenRepos, RepoState};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn head_oid(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<Option<String>, TrunkError> {
    on_repository::read(&activity, &state, move |repos| head_oid_inner(&path, repos)).await
}

/// Where HEAD is now, or `None` when it cannot be read as a commit.
///
/// A pending redo names the position it belongs on. Comparing it against this is
/// what stops the redo being replayed onto history it does not describe.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository. An unborn or
/// unreadable HEAD is not an error: it answers `None`.
pub fn head_oid_inner(path: &str, state_map: &OpenRepos) -> Result<Option<String>, TrunkError> {
    let repo = state_map.open(path)?;
    Ok(repo
        .head()
        .and_then(|h| h.peel_to_commit())
        .ok()
        .map(|commit| commit.id().to_string()))
}

/// HEAD's commit, when it is still `expected`, the commit the user acted on.
///
/// An action that waited its turn behind another writer runs on whatever that
/// writer left, so an action aimed at HEAD itself checks here, under its hold,
/// that HEAD is still the commit the user saw.
///
/// # Errors
///
/// Returns the git error when HEAD will not read, which is not the same as HEAD having moved.
pub(crate) fn head_if_still(
    repo: &git2::Repository,
    expected: CommitId,
) -> Result<Option<git2::Commit<'_>>, TrunkError> {
    let head = repo.head()?.peel_to_commit()?;
    Ok((head.id() == expected.oid()).then_some(head))
}
