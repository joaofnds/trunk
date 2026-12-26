use std::process::Output;

use git2::Repository;
use serde::Serialize;
use ts_rs::TS;

use super::action::RebaseTodoAction;
use super::messages::message_bindings;
use super::range::ensure_todo_lists_the_range;
use super::source::{RebaseSource, ensure_rebase_source};
use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};
use crate::git_process::{UsersGit, output_or, refusal, run};
use crate::operation::rebase_files::RebaseFiles;
use crate::operation::rebase_plan::{KEYED_REBASE_SETTINGS, KeyedRebaseEditor, RebasePlan};
use crate::write_gate;

/// # Errors
///
/// Returns the git error when HEAD will not read or the range walk fails,
/// `rebase_has_merge` when the range holds a merge commit, `rebase_todo_stale` when the
/// source ref or tip changed or the todo does not list the range, `io_error` when the todo
/// file will not write, and `rebase_error` carrying git's own message when `users_git` will
/// not run or the rebase fails.
pub fn start(
    repo: &Repository,
    expected_source: &RebaseSource,
    base_oid: Option<CommitId>,
    todo_items: &[RebaseTodoAction],
    users_git: UsersGit,
) -> Result<RebaseStartResult, TrunkError> {
    let scratch = scratch_dir()?;

    write_gate::hold_for_git(repo, |repo| {
        let source_oid = ensure_rebase_source(repo, expected_source)?;
        ensure_todo_lists_the_range(repo, source_oid, base_oid, todo_items)?;

        let plan = RebasePlan {
            todo: todo_items.iter().map(RebaseTodoAction::todo_line).collect(),
            messages: message_bindings(todo_items),
        };
        let sequence_editor = plan.write(scratch.path())?;
        let editor = KeyedRebaseEditor::write()?;
        let mut rebase = users_git(repo);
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
        let output = output_or(&mut rebase, Code::RebaseError)?;

        conclude(repo, &output, users_git)
    })
}

#[derive(Debug, Serialize, PartialEq, Eq, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RebaseStartResult {
    Completed,
    Stopped,
}

/// Tells a stop from a failure by what git records, never by its stderr prose. A refused
/// todo also leaves a rebase behind, having applied nothing, so finding one is not enough
/// to call it a pause.
fn conclude(
    repo: &Repository,
    output: &Output,
    users_git: UsersGit,
) -> Result<RebaseStartResult, TrunkError> {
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
        undo_unstarted_rebase(repo, &refused, users_git)?;
    }

    Err(TrunkError::new(Code::RebaseError, refused))
}

fn undo_unstarted_rebase(
    repo: &Repository,
    refused: &str,
    users_git: UsersGit,
) -> Result<(), TrunkError> {
    run(
        users_git(repo).args(["rebase", "--abort"]),
        Code::RebaseError,
    )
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
fn scratch_dir() -> Result<tempfile::TempDir, TrunkError> {
    let dir = tempfile::Builder::new().prefix("trunk-rebase-").tempdir()?;

    Ok(dir)
}

#[cfg(test)]
mod tests;
