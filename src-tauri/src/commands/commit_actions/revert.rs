use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use ts_rs::TS;

use super::on_repository;
use super::sequencer::{
    Conclusion, Sequencer, conclude, continue_sequence, nothing_to_commit, refuse_conflicts, skip,
    stopped_error,
};
use crate::state::OpenRepos;
use crate::user_git::UserGit;

/// A revert staged without conflicts, whose editor opens on `message`. A conflicted
/// revert is refused as `conflict_state` instead.
#[derive(Debug, serde::Serialize, TS)]
pub struct RevertBeginResult {
    pub message: Option<String>,
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn revert_commit_begin<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    oid: CommitId,
    app: AppHandle<R>,
) -> Result<RevertBeginResult, TrunkError> {
    on_repository::change_among_open(&activity, &app, path, move |repos, path| {
        revert_commit_begin_inner(path, oid, repos)
    })
    .await
    .map(|message| RevertBeginResult { message })
}

/// Stage a revert without committing, so the message can be edited first.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `conflict_in_progress` when
/// files are already conflicted, `staged_changes` when the index
/// differs from HEAD, `conflict_state` when the revert conflicts, `revert_empty` when HEAD
/// already undoes the commit's changes (the revert is then ended, since there is nothing
/// left to commit), and `revert_error` carrying git's own message when `git` will not run
/// or the revert fails for any other reason.
pub fn revert_commit_begin_inner(
    path: &str,
    oid: CommitId,
    state_map: &OpenRepos,
) -> Result<Option<String>, TrunkError> {
    let path_buf = state_map.path_for(path)?;
    state_map.hold_for_git(path, |repo| {
        refuse_conflicts(repo, "revert")?;
        refuse_staged_changes(repo)?;

        // Stage the revert without committing so the editor can edit the message.
        // git writes the default message (Revert "<subject>" + full 40-char OID) to
        // .git/MERGE_MSG. REVERT_HEAD is set; the wrapper emits repo-changed.
        let output = UserGit::in_dir(path_buf)
            .args(["revert", "--no-commit", "--", &oid.to_string()])
            .output()
            .map_err(|e| TrunkError::new(Code::RevertError, e.to_string()))?;

        if !output.status.success() {
            return Err(stopped_error(path_buf, &output, Code::RevertError));
        }
        if nothing_to_commit(path_buf, Sequencer::Revert)? {
            skip(path_buf, Sequencer::Revert)?;
            return Err(TrunkError::new(
                Code::RevertEmpty,
                "HEAD already undoes this commit's changes, so there was nothing to revert.",
            ));
        }

        // Read before the next writer can abort this revert or start another. The
        // message is git's verbatim default: `# Conflicts:` lines (conflicted revert)
        // are stripped at commit time via --cleanup=strip, never here.
        Ok(std::fs::read_to_string(repo.path().join("MERGE_MSG")).ok())
    })
}

/// git's own revert refuses while anything is staged, because its commit would take
/// the staged changes too, and Abort would then throw them away. `--no-commit`
/// skips that check, so it is made here.
fn refuse_staged_changes(repo: &git2::Repository) -> Result<(), TrunkError> {
    let head_tree = repo.head()?.peel_to_tree()?;
    let index = repo.index()?;
    let staged = repo.diff_tree_to_index(Some(&head_tree), Some(&index), None)?;
    if staged.deltas().len() == 0 {
        return Ok(());
    }

    Err(TrunkError::new(
        Code::StagedChanges,
        "Your staged changes would go into the revert commit. Commit or stash them, then revert.",
    ))
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn revert_continue<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    message: Option<String>,
    app: AppHandle<R>,
) -> Result<Conclusion, TrunkError> {
    continue_sequence(Sequencer::Revert, &activity, &app, path, message).await
}

/// Conclude a staged revert, skipping it when nothing is left to commit.
///
/// A revert that changes something is committed with `message`, or left in progress
/// as `NeedsMessage` when no message is given. A revert of several commits started
/// in a terminal then reverts the rest.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `conflict_state` when
/// the rest of a sequence stops on a conflict, and `revert_error` carrying git's
/// own message when `git` will not run or the commit fails.
pub fn revert_continue_inner(
    path: &str,
    message: Option<&str>,
    state_map: &OpenRepos,
) -> Result<Conclusion, TrunkError> {
    conclude(path, message, state_map, Sequencer::Revert)
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn revert_abort<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change_among_open(&activity, &app, path, move |repos, path| {
        revert_abort_inner(path, repos)
    })
    .await
}

/// Abandon an in-progress revert and restore a clean tree.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and `revert_error` carrying git's
/// own message when `git` will not run or the abort fails.
pub fn revert_abort_inner(path: &str, state_map: &OpenRepos) -> Result<(), TrunkError> {
    let path_buf = state_map.path_for(path)?;
    state_map.hold_for_git(path, |_| {
        // The recovery path for revert: clears REVERT_HEAD + restores a clean
        // tree. Without it a cancelled revert traps the user.
        UserGit::in_dir(path_buf)
            .args(["revert", "--abort"])
            .run(Code::RevertError)
    })
}

#[cfg(test)]
mod tests;
