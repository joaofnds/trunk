use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};

use super::on_repository;
use super::sequencer::{
    Conclusion, Sequencer, conclude, continue_sequence, nothing_to_commit, refuse_conflicts, skip,
    stopped_error,
};
use crate::state::OpenRepos;
use crate::user_git::{UserGit, refusal};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn cherry_pick<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    oid: CommitId,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change_among_open(&activity, &app, path, move |repos, path| {
        cherry_pick_inner(path, oid, repos)
    })
    .await
}

/// Cherry-pick a commit onto HEAD.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `conflict_in_progress` when
/// files are already conflicted, `conflict_state` when the pick conflicts,
/// `cherry_pick_empty` when HEAD already has the commit's changes (the pick is then ended,
/// since there is nothing left to commit), and `cherry_pick_error` carrying git's own
/// message when `git` will not run or the pick fails for any other reason.
pub fn cherry_pick_inner(
    path: &str,
    oid: CommitId,
    state_map: &OpenRepos,
) -> Result<(), TrunkError> {
    let path_buf = state_map.path_for(path)?;
    state_map.hold_for_git(path, |repo| {
        refuse_conflicts(repo, "cherry-pick")?;

        let output = UserGit::in_dir(path_buf)
            .args(["cherry-pick", "--", &oid.to_string()])
            .output()
            .map_err(|e| TrunkError::new(Code::CherryPickError, e.to_string()))?;

        if !output.status.success() {
            if nothing_to_commit(path_buf, Sequencer::CherryPick)? {
                skip(path_buf, Sequencer::CherryPick)?;
                return Err(TrunkError::new(Code::CherryPickEmpty, refusal(&output)));
            }
            return Err(stopped_error(path_buf, &output, Code::CherryPickError));
        }

        Ok(())
    })
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn cherry_pick_continue<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    message: Option<String>,
    app: AppHandle<R>,
) -> Result<Conclusion, TrunkError> {
    continue_sequence(Sequencer::CherryPick, &activity, &app, path, message).await
}

/// Conclude a conflicted cherry-pick, skipping it when nothing is left to commit.
///
/// A resolution that changes something is committed with `message`, or left in
/// progress as `NeedsMessage` when no message is given. A pick of several commits
/// started in a terminal then applies the rest.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `conflict_state` when
/// the rest of a sequence stops on a conflict, and `cherry_pick_error` carrying
/// git's own message when `git` will not run or the commit fails.
pub fn cherry_pick_continue_inner(
    path: &str,
    message: Option<&str>,
    state_map: &OpenRepos,
) -> Result<Conclusion, TrunkError> {
    conclude(path, message, state_map, Sequencer::CherryPick)
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn cherry_pick_abort<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change_among_open(&activity, &app, path, move |repos, path| {
        cherry_pick_abort_inner(path, repos)
    })
    .await
}

/// Abandon an in-progress cherry-pick and restore the previous tree.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and `cherry_pick_error` carrying
/// git's own message when `git` will not run or the abort fails.
pub fn cherry_pick_abort_inner(path: &str, state_map: &OpenRepos) -> Result<(), TrunkError> {
    let path_buf = state_map.path_for(path)?;
    state_map.hold_for_git(path, |_| {
        // merge_abort cannot stand in here: `git merge --abort` needs MERGE_HEAD,
        // which a cherry-pick never sets.
        UserGit::in_dir(path_buf)
            .args(["cherry-pick", "--abort"])
            .run(Code::CherryPickError)
    })
}
