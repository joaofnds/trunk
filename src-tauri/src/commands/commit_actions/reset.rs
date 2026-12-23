use serde::Deserialize;
use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use ts_rs::TS;

use super::on_repository;
use crate::state::OpenRepos;
use crate::user_git::UserGit;

/// How much of the working copy a reset moves with HEAD: nothing, the index, or the index
/// and the files.
#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq, TS)]
#[serde(rename_all = "lowercase")]
pub enum ResetMode {
    Soft,
    Mixed,
    Hard,
}

impl ResetMode {
    const fn flag(self) -> &'static str {
        match self {
            Self::Soft => "--soft",
            Self::Mixed => "--mixed",
            Self::Hard => "--hard",
        }
    }
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn reset_to_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    oid: CommitId,
    mode: ResetMode,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change_among_open(&activity, &app, path, move |repos, path| {
        reset_to_commit_inner(path, oid, mode, repos)
    })
    .await
}

/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and `reset_error` carrying git's
/// own message when `git` will not run or the reset fails.
pub fn reset_to_commit_inner(
    path: &str,
    oid: CommitId,
    mode: ResetMode,
    state_map: &OpenRepos,
) -> Result<(), TrunkError> {
    let location = state_map.path_for(path)?;

    state_map.hold_for_git(path, |_| {
        UserGit::in_dir(location)
            .args(["reset", mode.flag(), &oid.to_string()])
            .run(Code::ResetError)
    })
}
