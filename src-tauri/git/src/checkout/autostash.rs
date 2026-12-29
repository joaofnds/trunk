use std::process::Output;

use git2::Repository;

use super::{NewHead, PostCheckoutTrouble, switch_as_is};
use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};
use crate::git_process::{self, UsersGit, output_or, refusal};
use crate::operation::mid_operation::has_unmerged_paths;
use crate::stash;

/// `git switch --merge` stashes only since a recent git. Before that it merges the edits in
/// place, which unstages them and leaves no copy of one that conflicts.
///
/// # Errors
///
/// Returns `dirty_workdir` when git finds nothing it can stash, and git's own message when it
/// will not stash or switch. The edits are in place on each of these, unless the message says
/// that they are in the stash list.
pub(super) fn switch(
    repo: &Repository,
    to: &NewHead<'_>,
    users_git: UsersGit,
    refused: TrunkError,
) -> Result<PostCheckoutTrouble, TrunkError> {
    let name = format!("autostash while switching to '{}'", to.shown());
    let Some(edits) = stash_edits(repo, &name, users_git)? else {
        return Err(TrunkError::new(
            refused.code,
            format!(
                "{} Git stash leaves them out, so commit them first.",
                refused.message
            ),
        ));
    };

    let switched = switch_as_is(repo, to, users_git);

    match (switched, put_back(repo, edits, users_git)) {
        (switched, Ok(Restored::Whole)) => switched,
        (Ok(checked_out), restored) => {
            Ok(checked_out.with_edits_stashed(still_stashed(&name, restored)))
        }
        (Err(refused), restored) => Err(TrunkError::new(
            refused.code,
            format!(
                "{}\n\nAlso, {}",
                refused.message,
                still_stashed(&name, restored)
            ),
        )),
    }
}

/// `None` when git found nothing to stash, as with a submodule moved to another commit.
fn stash_edits(
    repo: &Repository,
    name: &str,
    users_git: UsersGit,
) -> Result<Option<CommitId>, TrunkError> {
    let newest_before = stash::newest(repo)?;
    let mut git = users_git(repo);
    git.args(["stash", "push", "--quiet", "--message", name]);
    let stashed = git_process::run(&mut git, Code::CheckoutError);
    let entry = stash::newest(repo)?.filter(|newest| Some(*newest) != newest_before);

    match (stashed, entry) {
        (Ok(()), entry) => Ok(entry),
        (Err(refused), None) => Err(refused),
        (Err(refused), Some(_)) => Err(TrunkError::new(
            refused.code,
            format!(
                "{}\n\nYour changes are in the stash list as \"{name}\".",
                refused.message
            ),
        )),
    }
}

enum Restored {
    Whole,
    Conflicted,
}

/// What was staged comes back staged where it fits what is now checked out. Where it does
/// not, git writes nothing, so the edits then come back unstaged.
fn put_back(
    repo: &Repository,
    edits: CommitId,
    users_git: UsersGit,
) -> Result<Restored, TrunkError> {
    let mut applied = apply(repo, edits, "--index", users_git)?;
    if !applied.status.success() && !has_unmerged_paths(repo)? {
        applied = apply(repo, edits, "--no-index", users_git)?;
    }

    if applied.status.success() {
        stash::remove(repo, edits)?;
        return Ok(Restored::Whole);
    }

    if has_unmerged_paths(repo)? {
        Ok(Restored::Conflicted)
    } else {
        Err(TrunkError::new(Code::CheckoutError, refusal(&applied)))
    }
}

fn apply(
    repo: &Repository,
    edits: CommitId,
    staged: &str,
    users_git: UsersGit,
) -> Result<Output, TrunkError> {
    let mut git = users_git(repo);
    git.args(["stash", "apply", "--quiet", staged, &edits.to_string()]);

    output_or(&mut git, Code::CheckoutError)
}

fn still_stashed(name: &str, restored: Result<Restored, TrunkError>) -> String {
    match restored {
        Ok(_) => "putting your changes back conflicted. Resolve the conflicts before continuing. Your changes are also saved in the stash.".to_owned(),
        Err(cause) => format!(
            "your changes could not be put back. They are in the stash list as \"{name}\". {}",
            cause.message
        ),
    }
}
