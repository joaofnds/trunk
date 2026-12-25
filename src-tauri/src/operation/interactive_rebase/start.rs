use std::path::Path;
use std::process::Output;

use serde::Serialize;
use trunk_git::commit_id::CommitId;
use trunk_git::editor::{KEYED_REBASE_SETTINGS, KeyedRebaseEditor};
use trunk_git::error::{Code, TrunkError};
use trunk_git::rebase_files::RebaseFiles;
use trunk_git::write_gate;
use ts_rs::TS;

use super::action::RebaseTodoAction;
use super::range::ensure_todo_lists_the_range;
use super::sequence_editor;
use super::source::{RebaseSource, ensure_rebase_source};
use crate::user_git::{UserGit, refusal};

/// Run an interactive rebase from a prepared todo list.
///
/// # Errors
///
/// Returns the git error when the range walk fails, `rebase_has_merge` when the range holds
/// a merge commit, `rebase_todo_stale` when the source ref or tip changed or the todo does
/// not list the range, `io_error` when the todo file will not write, and `rebase_error`
/// carrying git's own message when `git` will not run or the rebase fails.
pub fn start(
    repo: &git2::Repository,
    expected_source: &RebaseSource,
    base_oid: Option<CommitId>,
    todo_items: &[RebaseTodoAction],
) -> Result<RebaseStartResult, TrunkError> {
    let scratch = scratch_dir()?;

    write_gate::hold_for_git(repo, |repo| {
        let source_oid = ensure_rebase_source(repo, expected_source)?;
        ensure_todo_lists_the_range(repo, source_oid, base_oid, todo_items)?;
        run(repo, expected_source, base_oid, todo_items, scratch.path())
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

fn run(
    repo: &git2::Repository,
    expected_source: &RebaseSource,
    base_oid: Option<CommitId>,
    todo_items: &[RebaseTodoAction],
    scratch: &Path,
) -> Result<RebaseStartResult, TrunkError> {
    let sequence_editor = sequence_editor::write(scratch, todo_items)?;
    let editor = KeyedRebaseEditor::write()?;

    let mut rebase = UserGit::in_repository(repo);
    rebase
        .args(KEYED_REBASE_SETTINGS)
        // The plan is already in the order the user chose.
        .args(["rebase", "-i", "--no-autosquash"])
        .env("GIT_SEQUENCE_EDITOR", sequence_editor)
        .env("GIT_EDITOR", editor.command());
    match base_oid {
        Some(base) => rebase.args(["--", &base.to_string()]),
        None => rebase.args(["--root"]),
    };

    // The Trunk writer gate covers this check through Git's exit. An external
    // process can still change HEAD before Git reads it from the worktree.
    ensure_rebase_source(repo, expected_source)?;
    let output = rebase
        .output()
        .map_err(|e| TrunkError::new(Code::RebaseError, e.to_string()))?;

    conclude(repo, &output)
}

/// Tells a stop from a failure by what git records, never by its stderr prose. A refused
/// todo also leaves a rebase behind, having applied nothing, so finding one is not enough
/// to call it a pause.
fn conclude(repo: &git2::Repository, output: &Output) -> Result<RebaseStartResult, TrunkError> {
    let rebase = RebaseFiles::of(repo.path());
    if let Some(rebase) = &rebase
        && rebase.stopped_at()?.is_some()
    {
        return Ok(RebaseStartResult::Stopped);
    }

    if output.status.success() {
        return Ok(RebaseStartResult::Completed);
    }

    let refused = refusal(output);
    if rebase.is_some_and(|rebase| rebase.refused_its_todo()) {
        undo_unstarted_rebase(repo, &refused)?;
    }
    Err(TrunkError::new(Code::RebaseError, refused))
}

fn undo_unstarted_rebase(repo: &git2::Repository, refused: &str) -> Result<(), TrunkError> {
    UserGit::in_repository(repo)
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
pub(super) fn scratch_dir() -> Result<tempfile::TempDir, TrunkError> {
    let dir = tempfile::Builder::new().prefix("trunk-rebase-").tempdir()?;

    Ok(dir)
}

#[cfg(test)]
mod tests;
