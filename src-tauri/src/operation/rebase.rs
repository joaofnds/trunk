use trunk_git::conflict_stop::ConflictStop;
use trunk_git::editor::{KEYED_REBASE_SETTINGS, KeyedRebaseEditor};
use trunk_git::error::{Code, TrunkError};
use trunk_git::mid_operation::has_unmerged_paths;
use trunk_git::rebase_files::RebaseFiles;
use trunk_git::write_gate;

use crate::user_git::{UserGit, refusal};

/// Rebase the current branch onto another.
///
/// # Errors
///
/// Returns `rebase_error` carrying git's own message when `git` will not run or the rebase
/// fails.
pub fn start(repo: &git2::Repository, onto_branch: &str) -> Result<(), TrunkError> {
    write_gate::hold_for_git(repo, |repo| {
        run(
            repo,
            UserGit::in_repository(repo).args(["rebase", "--", onto_branch]),
        )
    })
}

/// Continue a paused rebase past the conflict just resolved, under `message` when the
/// stopped commit is given a new one.
///
/// # Errors
///
/// Returns `unresolved_conflicts` when a file is still conflicted, and `rebase_error`
/// carrying git's own message when `git` will not run or the step fails.
pub fn resume(repo: &git2::Repository, message: Option<&str>) -> Result<(), TrunkError> {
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

        resume_with(repo, "--continue")
    })
}

/// Skip the commit a rebase is stuck on and carry on.
///
/// # Errors
///
/// Returns `rebase_error` carrying git's own message when `git` will not run or the skip
/// fails.
pub fn skip(repo: &git2::Repository) -> Result<(), TrunkError> {
    write_gate::hold_for_git(repo, |repo| resume_with(repo, "--skip"))
}

/// Abandon an in-progress rebase and restore the original branch.
///
/// # Errors
///
/// Returns `rebase_error` carrying git's own message when `git` will not run or the abort
/// fails.
pub fn abort(repo: &git2::Repository) -> Result<(), TrunkError> {
    write_gate::hold_for_git(repo, |repo| {
        UserGit::in_repository(repo)
            .args(["rebase", "--abort"])
            .run(Code::RebaseError)
    })
}

/// Resumes the todo list with `git rebase <step>`.
///
/// It can open an editor for a reword or squash, and this subprocess has no TTY, so an
/// inherited interactive editor would block it forever.
fn resume_with(repo: &git2::Repository, step: &str) -> Result<(), TrunkError> {
    let editor = KeyedRebaseEditor::write()?;

    run(
        repo,
        UserGit::in_repository(repo)
            .args(KEYED_REBASE_SETTINGS)
            .args(["rebase", step])
            .env("GIT_EDITOR", editor.command()),
    )
}

/// Runs a git command that starts or resumes a rebase. A conflict stop it reaches is a
/// pause the user works through, not a failure.
fn run(repo: &git2::Repository, rebase: &mut UserGit) -> Result<(), TrunkError> {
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
