use tauri::{AppHandle, Runtime};
use trunk_git::conflict_stop::ConflictStop;
use trunk_git::error::{Code, TrunkError};
use trunk_git::repository::has_unmerged_paths;

use super::on_repository;
use super::read::rebase_dir;
use crate::state::OpenRepos;
use crate::user_git::{UserGit, refusal};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn rebase_branch<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    onto_branch: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change_among_open(&activity, &app, path, move |repos, path| {
        rebase_branch_inner(path, &onto_branch, repos)
    })
    .await
}

/// Rebase the current branch onto another.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and `rebase_error` carrying git's
/// own message when `git` will not run or the rebase fails.
pub fn rebase_branch_inner(
    path: &str,
    onto_branch: &str,
    state_map: &OpenRepos,
) -> Result<(), TrunkError> {
    let path_buf = state_map.path_for(path)?;
    state_map.hold_for_git(path, |repo| {
        run_rebase(
            repo,
            UserGit::in_dir(path_buf).args(["rebase", "--", onto_branch]),
        )
    })
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn rebase_continue<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    message: Option<String>,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change_among_open(&activity, &app, path, move |repos, path| {
        rebase_continue_inner(path, message.as_deref(), repos)
    })
    .await
}

/// Continue a paused rebase past the conflict just resolved.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `unresolved_conflicts` when a
/// file is still conflicted, and `rebase_error` carrying git's own message when `git` will
/// not run or the step fails.
pub fn rebase_continue_inner(
    path: &str,
    message: Option<&str>,
    state_map: &OpenRepos,
) -> Result<(), TrunkError> {
    let path_buf = state_map.path_for(path)?;
    state_map.hold_for_git(path, |repo| {
        if has_unmerged_paths(repo)? {
            return Err(TrunkError::new(
                Code::UnresolvedConflicts,
                "Resolve all conflicts before continuing",
            ));
        }

        if let Some(msg) = message {
            let msg_file = rebase_dir(repo).join("message");
            if msg_file.exists() {
                std::fs::write(&msg_file, msg)
                    .map_err(|e| TrunkError::new(Code::IoError, e.to_string()))?;
            }
        }

        let editor = trunk_git::editor::keyed_rebase_editor()?;
        run_rebase(
            repo,
            rebase_command(path_buf, "--continue").env("GIT_EDITOR", editor.script_path()),
        )
    })
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn rebase_skip<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change_among_open(&activity, &app, path, move |repos, path| {
        rebase_skip_inner(path, repos)
    })
    .await
}

/// Skip the commit a rebase is stuck on and carry on.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and `rebase_error` carrying git's
/// own message when `git` will not run or the skip fails.
pub fn rebase_skip_inner(path: &str, state_map: &OpenRepos) -> Result<(), TrunkError> {
    let path_buf = state_map.path_for(path)?;
    state_map.hold_for_git(path, |repo| {
        let editor = trunk_git::editor::keyed_rebase_editor()?;
        run_rebase(
            repo,
            rebase_command(path_buf, "--skip").env("GIT_EDITOR", editor.script_path()),
        )
    })
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn rebase_abort<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change_among_open(&activity, &app, path, move |repos, path| {
        rebase_abort_inner(path, repos)
    })
    .await
}

/// Abandon an in-progress rebase and restore the original branch.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and `rebase_error` carrying git's
/// own message when `git` will not run or the abort fails.
pub fn rebase_abort_inner(path: &str, state_map: &OpenRepos) -> Result<(), TrunkError> {
    let path_buf = state_map.path_for(path)?;
    state_map.hold_for_git(path, |_| {
        rebase_command(path_buf, "--abort").run(Code::RebaseError)
    })
}

/// `git rebase <step>`.
///
/// A step that resumes the todo list can open an editor for a reword or squash, and
/// this subprocess has no TTY, so an inherited interactive editor would block it
/// forever. Resuming callers set `GIT_EDITOR` to `trunk_git::editor::keyed_rebase_editor`,
/// which needs no TTY and delivers the messages an interactive rebase filed before it
/// stopped. `--abort` opens no editor.
fn rebase_command(dir: &std::path::Path, step: &str) -> UserGit {
    let mut cmd = UserGit::in_dir(dir);
    cmd.args(["rebase", step]);
    cmd
}

/// Runs a git command that starts or resumes a rebase. A conflict stop it reaches is a
/// pause the user works through, not a failure.
fn run_rebase(repo: &git2::Repository, rebase: &mut UserGit) -> Result<(), TrunkError> {
    let before = ConflictStop::read(repo)?;

    let output = rebase
        .output()
        .map_err(|e| TrunkError::new(Code::RebaseError, e.to_string()))?;
    if output.status.success() {
        return Ok(());
    }

    let after = ConflictStop::read(repo)?;
    if after.is_some() && after != before {
        return Ok(());
    }

    Err(TrunkError::new(Code::RebaseError, refusal(&output)))
}
