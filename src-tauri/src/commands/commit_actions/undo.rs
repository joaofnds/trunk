use tauri::{AppHandle, Runtime, State};
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::undo::{self, UNDO_ACTION, Undo};

use super::on_repository;
use super::reflogged_reset::run_reflogged_reset;
use crate::state::{OpenRepos, RepoState};
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Serialize, Clone, TS)]
pub struct UndoResult {
    /// Where the undo left HEAD. A redo restores the undone commit onto this
    /// position and nowhere else: replayed after a checkout, a reset or a new
    /// commit it would move the branch off that history, so the caller carries
    /// this to tell the two apart.
    pub head_oid: String,
    /// The commit the undo took back. Redo moves the branch back to it, so the
    /// same commit returns rather than a new one built from today's index.
    pub undone_oid: String,
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn undo_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    expected_head_oid: CommitId,
    app: AppHandle<R>,
) -> Result<UndoResult, TrunkError> {
    on_repository::change_among_open(&activity, &app, path, move |repos, path| {
        undo_commit_inner(path, expected_head_oid, repos)
    })
    .await
}

/// Soft-reset HEAD by one commit, returning the commit it took back and where HEAD landed, so
/// a redo can restore that commit onto that position.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `undo_stale` when HEAD is no
/// longer `expected_head_oid`, the commit the user pressed Undo on, `nothing_to_undo` for the
/// initial commit or a HEAD that last moved by something other than a commit,
/// `merge_commit` for a merge, `undo_error` carrying git's own message when
/// the reset fails, and the git error when HEAD or its log will not read.
pub fn undo_commit_inner(
    path: &str,
    expected_head_oid: CommitId,
    state_map: &OpenRepos,
) -> Result<UndoResult, TrunkError> {
    let dir = state_map.path_for(path)?;
    state_map.hold_for_git(path, |repo| {
        // Read under the hold: an undo queued behind a pull or a commit would otherwise
        // take back the commit that landed meanwhile, not the one the user pressed Undo on.
        let undo = Undo::of_head(repo, expected_head_oid)?;
        run_reflogged_reset(dir, UNDO_ACTION, &["--soft", "HEAD~1"], Code::UndoError)?;

        Ok(UndoResult {
            head_oid: undo.lands_on.to_string(),
            undone_oid: undo.undone.to_string(),
        })
    })
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn check_undo_available(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<bool, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        check_undo_available_inner(&path, repos)
    })
    .await
}

/// Whether HEAD is a commit with exactly one parent, made by a commit since HEAD last moved
/// any other way, so it can be undone.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when HEAD's log
/// will not read. An unborn or unreadable HEAD is not an error: it answers false.
pub fn check_undo_available_inner(path: &str, state_map: &OpenRepos) -> Result<bool, TrunkError> {
    undo::is_available(&state_map.open(path)?)
}
