use std::process::Command;

use git2::Repository;

use crate::error::{Code, TrunkError};
use crate::git_process::{UsersGit, output_or, refusal, run};
use crate::head;
use crate::operation::conflict_stop::{ConflictStop, Outcome};
use crate::operation::integration::Integration;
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
) -> Result<Integration, TrunkError> {
    write_gate::hold_for_git(repo, |repo| {
        let before = head::commit_id(repo)?;
        let ended = run_to_a_stop(repo, users_git(repo).args(["rebase", "--", &onto_branch.0]))?;

        Integration::of(repo, ended, before)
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
        refuse_one_that_never_began(repo)?;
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
    write_gate::hold_for_git(repo, |repo| {
        refuse_one_that_never_began(repo)?;

        resume_with(repo, "--skip", users_git)
    })
}

/// # Errors
///
/// Returns `rebase_error` carrying git's own message when `users_git` will not run or the abort
/// fails.
pub fn abort(repo: &Repository, users_git: UsersGit) -> Result<(), TrunkError> {
    write_gate::hold_for_git(repo, |repo| {
        if let Some(rebase) = one_that_never_began(repo) {
            return end_one_that_never_began(repo, &rebase, users_git);
        }

        run(
            users_git(repo).args(["rebase", "--abort"]),
            Code::RebaseError,
        )
    })
}

fn one_that_never_began(repo: &Repository) -> Option<RebaseFiles> {
    RebaseFiles::of(repo.path()).filter(RebaseFiles::never_began)
}

/// Git's own skip empties the working tree before it finds that there is nothing to skip.
fn refuse_one_that_never_began(repo: &Repository) -> Result<(), TrunkError> {
    if one_that_never_began(repo).is_none() {
        return Ok(());
    }

    Err(TrunkError::new(
        Code::RebaseError,
        "This rebase was cut off before it began. Abort it to end it and to get your \
         uncommitted changes back.",
    ))
}

/// As git ends one a hook refuses: HEAD has not moved, so only the changes it had set
/// aside go back.
fn end_one_that_never_began(
    repo: &Repository,
    rebase: &RebaseFiles,
    users_git: UsersGit,
) -> Result<(), TrunkError> {
    let Some(held) = rebase.autostash()? else {
        return quit(repo, users_git);
    };

    let put_back = run(
        users_git(repo).args(["stash", "apply", &held.to_string()]),
        Code::RebaseError,
    );
    if put_back.is_ok() {
        rebase.forget_autostash()?;
    }

    // Git puts a change it still holds in the stash list.
    quit(repo, users_git)?;

    put_back.map_err(|refused| {
        TrunkError::new(
            Code::RebaseError,
            format!(
                "The rebase has ended, but your uncommitted changes could not be put back \
                 cleanly. They are in the stash list as \"autostash\".\n\n{}",
                refused.message
            ),
        )
    })
}

fn quit(repo: &Repository, users_git: UsersGit) -> Result<(), TrunkError> {
    run(
        users_git(repo).args(["rebase", "--quit"]),
        Code::RebaseError,
    )
}

/// `git rebase <step>` can open an editor for a reword or squash, and this subprocess has
/// no TTY, so an inherited interactive editor would block it forever.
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
