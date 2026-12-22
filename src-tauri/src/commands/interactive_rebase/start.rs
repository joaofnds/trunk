use std::path::{Path, PathBuf};
use std::process::Output;
use ts_rs::TS;

use serde::Serialize;
use tauri::{AppHandle, Runtime};
use trunk_git::error::{Code, TrunkError};

use super::action::RebaseTodoAction;
use super::messages::{EditedMessages, io_error};
use super::on_repository;
use super::range::ensure_todo_lists_the_range;
use super::source::{RebaseSource, ensure_rebase_source};
use crate::state::OpenRepos;
use crate::user_git::{UserGit, refusal};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn start_interactive_rebase<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    source: RebaseSource,
    base_oid: Option<String>,
    todo_items: Vec<RebaseTodoAction>,
    app: AppHandle<R>,
) -> Result<RebaseStartResult, TrunkError> {
    let session = new_session_dir()?;
    let session_dir = session.path().to_path_buf();

    on_repository::change(&activity, &app, path, move |repos, path| {
        start_interactive_rebase_blocking(
            path,
            &source,
            base_oid.as_deref(),
            &todo_items,
            &session_dir,
            repos,
        )
    })
    .await
}

/// Run an interactive rebase from a prepared todo list.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `invalid_oid` when `base_oid`
/// will not parse, the git error when the range walk fails, `rebase_has_merge` when the
/// range holds a merge commit, `rebase_todo_stale` when the source ref or tip changed
/// or the todo does not list the range,
/// `io_error` when the todo file will not write, and `rebase_error` carrying git's own
/// message when `git` will not run or the rebase fails.
pub fn start_interactive_rebase_blocking(
    path: &str,
    expected_source: &RebaseSource,
    base_oid: Option<&str>,
    todo_items: &[RebaseTodoAction],
    session_dir: &Path,
    state_map: &OpenRepos,
) -> Result<RebaseStartResult, TrunkError> {
    state_map.hold_for_git(path, |repo| {
        let source_oid = ensure_rebase_source(repo, expected_source)?;
        ensure_todo_lists_the_range(repo, source_oid, base_oid, todo_items)?;
        run_interactive_rebase(repo, expected_source, base_oid, todo_items, session_dir)
    })
}

/// How a started rebase ended.
///
/// `Stopped` is a pause the staging panel's banner owns, not a failure, so it stays on
/// the `Ok` path and keeps the graph insert and the `repo-changed` emit the
/// conflict-resolution UI needs.
#[derive(Debug, Serialize, PartialEq, Eq, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RebaseStartResult {
    Completed,
    Stopped,
}

fn run_interactive_rebase(
    repo: &git2::Repository,
    expected_source: &RebaseSource,
    base_oid: Option<&str>,
    todo_items: &[RebaseTodoAction],
    session_dir: &Path,
) -> Result<RebaseStartResult, TrunkError> {
    let work_tree = repo.workdir().ok_or_else(|| {
        TrunkError::new(
            Code::RebaseError,
            "A bare repository has no work tree to rebase",
        )
    })?;
    let sequence_editor = write_sequence_editor(session_dir, todo_items)?;
    let messages = EditedMessages::write(repo, todo_items)?;
    let editor = trunk_git::editor::keyed_rebase_editor()?;

    let mut rebase = UserGit::in_dir(work_tree);
    rebase
        .args(["rebase", "-i"])
        .env("GIT_SEQUENCE_EDITOR", sequence_editor)
        .env("GIT_EDITOR", editor.script_path());
    match base_oid {
        Some(base) => rebase.args(["--", base]),
        None => rebase.args(["--root"]),
    };

    // The Trunk writer gate covers this check through Git's exit. An external
    // process can still change HEAD before Git reads it from the worktree.
    if let Err(error) = ensure_rebase_source(repo, expected_source) {
        messages.clear();
        return Err(error);
    }
    let output = rebase
        .output()
        .map_err(|e| TrunkError::new(Code::RebaseError, e.to_string()))?;

    conclude(repo, work_tree, &messages, &output)
}

/// The script git runs in place of an editor for the todo, which puts `todo_items` there.
fn write_sequence_editor(
    session_dir: &Path,
    todo_items: &[RebaseTodoAction],
) -> Result<PathBuf, TrunkError> {
    let todo = session_dir.join("trunk-rebase-todo");
    let lines: String = todo_items.iter().map(RebaseTodoAction::todo_line).collect();
    std::fs::write(&todo, lines).map_err(io_error)?;

    let script = session_dir.join("trunk-seq-editor.sh");
    let copy_todo = format!(
        "#!/bin/sh\ncp {} \"$1\"\n",
        trunk_git::editor::shell_single_quote(&todo.display().to_string()),
    );
    std::fs::write(&script, copy_todo).map_err(io_error)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
            .map_err(io_error)?;
    }

    Ok(script)
}

/// Tells a stop from a failure by the marker git writes, never by its stderr prose. A
/// refused todo also leaves `rebase-merge` behind, having applied nothing, so the
/// directory alone would report a refusal as a benign pause.
fn conclude(
    repo: &git2::Repository,
    work_tree: &Path,
    messages: &EditedMessages,
    output: &Output,
) -> Result<RebaseStartResult, TrunkError> {
    let rebase_dir = repo.path().join("rebase-merge");
    if rebase_dir.join("stopped-sha").exists() {
        return Ok(RebaseStartResult::Stopped);
    }

    if output.status.success() {
        if !rebase_dir.exists() {
            messages.clear();
        }
        return Ok(RebaseStartResult::Completed);
    }

    let refused = refusal(output);
    let applied_nothing = !rebase_dir.join("done").exists();
    if rebase_dir.exists() && applied_nothing {
        undo_unstarted_rebase(work_tree, &refused)?;
        messages.clear();
    }
    Err(TrunkError::new(Code::RebaseError, refused))
}

fn undo_unstarted_rebase(work_tree: &Path, refused: &str) -> Result<(), TrunkError> {
    UserGit::in_dir(work_tree)
        .args(["rebase", "--abort"])
        .run(Code::RebaseError)
        .map_err(|abort| {
            TrunkError::new(
                Code::RebaseError,
                format!(
                    "{refused}\n\nThe rebase could not be undone, so it is still in progress: {}",
                    abort.message
                ),
            )
        })
}

/// One scratch directory per invocation, removed when this value drops.
///
/// Keying it by process id shared it across every concurrent rebase in an app
/// whose `RepoState` holds many repositories: a second todo write replaced the
/// first while git may not have read it yet, and whichever rebase finished
/// first deleted the other's editor scripts mid-run. Dropping rather than an
/// explicit remove also covers the early returns, which leaked an executable
/// script directory at a guessable path.
pub(super) fn new_session_dir() -> Result<tempfile::TempDir, TrunkError> {
    tempfile::Builder::new()
        .prefix("trunk-rebase-")
        .tempdir()
        .map_err(io_error)
}

#[cfg(test)]
mod tests;
