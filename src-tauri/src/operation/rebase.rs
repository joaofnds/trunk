use trunk_git::conflict_stop::ConflictStop;
use trunk_git::editor::keyed_rebase_editor;
use trunk_git::error::{Code, TrunkError};
use trunk_git::mid_operation::has_unmerged_paths;
use trunk_git::write_gate;

use super::in_progress::rebase_dir;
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

        let message_file = rebase_dir(repo).join("message");
        if let Some(message) = message
            && message_file.exists()
        {
            std::fs::write(&message_file, message)
                .map_err(|e| TrunkError::new(Code::IoError, e.to_string()))?;
        }

        let editor = keyed_rebase_editor()?;
        run(
            repo,
            step(repo, "--continue").env("GIT_EDITOR", editor.script_path()),
        )
    })
}

/// Skip the commit a rebase is stuck on and carry on.
///
/// # Errors
///
/// Returns `rebase_error` carrying git's own message when `git` will not run or the skip
/// fails.
pub fn skip(repo: &git2::Repository) -> Result<(), TrunkError> {
    write_gate::hold_for_git(repo, |repo| {
        let editor = keyed_rebase_editor()?;
        run(
            repo,
            step(repo, "--skip").env("GIT_EDITOR", editor.script_path()),
        )
    })
}

/// Abandon an in-progress rebase and restore the original branch.
///
/// # Errors
///
/// Returns `rebase_error` carrying git's own message when `git` will not run or the abort
/// fails.
pub fn abort(repo: &git2::Repository) -> Result<(), TrunkError> {
    write_gate::hold_for_git(repo, |repo| step(repo, "--abort").run(Code::RebaseError))
}

/// `git rebase <step>`.
///
/// A step that resumes the todo list can open an editor for a reword or squash, and
/// this subprocess has no TTY, so an inherited interactive editor would block it
/// forever. Resuming callers set `GIT_EDITOR` to `trunk_git::editor::keyed_rebase_editor`,
/// which needs no TTY and delivers the messages an interactive rebase filed before it
/// stopped. `--abort` opens no editor.
fn step(repo: &git2::Repository, step: &str) -> UserGit {
    let mut git = UserGit::in_repository(repo);
    git.args(["rebase", step]);
    git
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
