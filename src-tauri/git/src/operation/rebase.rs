use std::process::Command;

use git2::Repository;

use crate::error::{Code, TrunkError};
use crate::git_process::{UsersGit, output_or, refusal, run};
use crate::operation::conflict_stop::{ConflictStop, Outcome};
use crate::operation::mid_operation::has_unmerged_paths;
use crate::operation::rebase_files::RebaseFiles;
use crate::operation::rebase_plan::{KEYED_REBASE_SETTINGS, KeyedRebaseEditor};
use crate::ref_name::RefName;
use crate::write_gate;

/// # Errors
///
/// Returns `rebase_error` carrying git's own message when `users_git` will not run or the rebase
/// fails.
pub fn start(
    repo: &Repository,
    onto_branch: &RefName,
    users_git: UsersGit,
) -> Result<Outcome, TrunkError> {
    write_gate::hold_for_git(repo, |repo| {
        run_to_a_stop(repo, users_git(repo).args(["rebase", "--", &onto_branch.0]))
    })
}

/// # Errors
///
/// Returns `unresolved_conflicts` when a file is still conflicted, and `rebase_error`
/// carrying git's own message when `users_git` will not run or the step fails.
pub fn resume(
    repo: &Repository,
    message: Option<&str>,
    users_git: UsersGit,
) -> Result<Outcome, TrunkError> {
    write_gate::hold_for_git(repo, |repo| {
        if has_unmerged_paths(repo)? {
            return Err(TrunkError::new(
                Code::UnresolvedConflicts,
                "Resolve all conflicts before continuing",
            ));
        }

        // Set even when it is the one on show, since git drops lines it takes for comments
        // from a message that nobody planned.
        if let Some(rebase) = RebaseFiles::of(repo.path())
            && let Some(shown) = rebase.message()?
        {
            rebase.set_message(message.unwrap_or(&shown))?;
        }

        resume_with(repo, "--continue", users_git)
    })
}

/// # Errors
///
/// Returns `rebase_error` carrying git's own message when `users_git` will not run or the skip
/// fails.
pub fn skip(repo: &Repository, users_git: UsersGit) -> Result<Outcome, TrunkError> {
    write_gate::hold_for_git(repo, |repo| resume_with(repo, "--skip", users_git))
}

/// # Errors
///
/// Returns `rebase_error` carrying git's own message when `users_git` will not run or the abort
/// fails.
pub fn abort(repo: &Repository, users_git: UsersGit) -> Result<(), TrunkError> {
    write_gate::hold_for_git(repo, |repo| {
        run(
            users_git(repo).args(["rebase", "--abort"]),
            Code::RebaseError,
        )
    })
}

/// Resumes the todo list with `git rebase <step>`.
///
/// It can open an editor for a reword or squash, and this subprocess has no TTY, so an
/// inherited interactive editor would block it forever.
fn resume_with(repo: &Repository, step: &str, users_git: UsersGit) -> Result<Outcome, TrunkError> {
    let editor = KeyedRebaseEditor::write()?;

    run_to_a_stop(
        repo,
        users_git(repo)
            .args(KEYED_REBASE_SETTINGS)
            .args(["rebase", step])
            .env("GIT_EDITOR", editor.command()),
    )
}

pub(super) fn run_to_a_stop(
    repo: &Repository,
    rebase: &mut Command,
) -> Result<Outcome, TrunkError> {
    let before = ConflictStop::read(repo)?;
    let output = output_or(rebase, Code::RebaseError)?;
    let after = ConflictStop::read(repo)?;

    if let Some(stop) = after
        && before != after
    {
        return Ok(Outcome::Stopped(stop));
    }

    if !output.status.success() {
        return Err(TrunkError::new(Code::RebaseError, refusal(&output)));
    }

    // Git also exits with success where the rebase's list tells it to break.
    if RebaseFiles::of(repo.path()).is_some() {
        return ConflictStop::of_rebase_at_head(repo).map(Outcome::Stopped);
    }

    Ok(Outcome::Landed)
}

#[cfg(all(test, unix))]
mod tests;
