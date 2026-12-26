use git2::Repository;
use serde::Serialize;
use ts_rs::TS;

use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};
use crate::git_process::{UsersGit, output_or, refusal, run};
use crate::operation::conflict_stop::ConflictStop;
use crate::operation::in_progress::OperationKind;
use crate::operation::{commit, prepared_message};
use crate::ref_name::RefName;
use crate::write_gate;

#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MergeBeginResult {
    FastForwarded,
    Ready { message: String },
    Stopped(ConflictStop),
}

/// # Errors
///
/// Returns a `git_*` code when libgit2 cannot read the repository, `merge_error`
/// carrying git's own message when `users_git` will not run or the merge fails, and
/// `io_error` when the merge is staged and its message will not read.
pub fn start(
    repo: &Repository,
    branch: &RefName,
    users_git: UsersGit,
) -> Result<MergeBeginResult, TrunkError> {
    write_gate::hold_for_git(repo, |repo| {
        merge(repo, &typed_name(repo, branch), users_git)
    })
}

/// # Errors
///
/// Returns `merge_error` when the merge has already ended, `users_git` will not run, or the
/// commit fails.
pub fn conclude(repo: &Repository, message: &str, users_git: UsersGit) -> Result<(), TrunkError> {
    write_gate::hold_for_git(repo, |repo| {
        if !is_merging(repo) {
            return Err(TrunkError::new(
                Code::MergeError,
                "The merge has already ended, so nothing was committed.",
            ));
        }

        commit::conclude(repo, message, Code::MergeError, users_git)
    })
}

/// # Errors
///
/// Returns `merge_error` carrying git's own message when `users_git` will not run or the abort
/// fails.
pub fn abort(repo: &Repository, users_git: UsersGit) -> Result<(), TrunkError> {
    write_gate::hold_for_git(repo, |repo| {
        run(users_git(repo).args(["merge", "--abort"]), Code::MergeError)
    })
}

/// # Errors
///
/// Returns `merge_error` when `users_git` will not run, and `not_fast_forward` carrying git's own
/// message when the merge is not a fast-forward.
pub fn fast_forward(
    repo: &Repository,
    target: CommitId,
    users_git: UsersGit,
) -> Result<(), TrunkError> {
    write_gate::hold_for_git(repo, |repo| {
        let output = output_or(
            users_git(repo).args(["merge", "--ff-only", "--", &target.to_string()]),
            Code::MergeError,
        )?;
        if !output.status.success() {
            return Err(TrunkError::new(Code::NotFastForward, refusal(&output)));
        }

        Ok(())
    })
}

/// Merge `branch` into HEAD, stopping before the merge commit. Whether a branch strictly
/// ahead gets one is git's to decide, from `merge.ff` and the branch's `mergeOptions`.
fn merge(
    repo: &Repository,
    branch: &str,
    users_git: UsersGit,
) -> Result<MergeBeginResult, TrunkError> {
    let already_merging = is_merging(repo);

    let output = output_or(
        users_git(repo).args(["merge", "--no-commit", "--", branch]),
        Code::MergeError,
    )?;

    let started = !already_merging && is_merging(repo);
    if !output.status.success() {
        // A merge under --no-commit that started and still failed met a conflict. Its
        // index can hold none, when rerere.autoupdate staged the resolutions it knew.
        if started {
            return ConflictStop::of_merge(repo).map(MergeBeginResult::Stopped);
        }

        return Err(TrunkError::new(Code::MergeError, refusal(&output)));
    }

    if !started {
        return Ok(MergeBeginResult::FastForwarded);
    }

    Ok(MergeBeginResult::Ready {
        message: prepared_message::read(repo)?.unwrap_or_default(),
    })
}

fn is_merging(repo: &Repository) -> bool {
    OperationKind::under_way(repo) == Some(OperationKind::Merge)
}

/// The name a user would type for the reference `branch` names: its short form,
/// when that resolves back to the same reference. Git writes the name it is given
/// into the merge message and the in-progress banner reads it back, so a full
/// `refs/heads/feature` would read "Merge branch 'refs/heads/feature'". A short
/// name another reference shadows, as a tag of the same name does, stays full,
/// because git would merge the tag. So does a short name git reads as something
/// other than a branch: a whole object id names that commit, and `-` names the
/// branch checked out before this one.
fn typed_name(repo: &Repository, RefName(branch): &RefName) -> String {
    let Ok(reference) = repo.find_reference(branch) else {
        return branch.to_owned();
    };

    let Ok(short) = reference.shorthand() else {
        return branch.to_owned();
    };

    let resolves_back = repo
        .resolve_reference_from_short_name(short)
        .is_ok_and(|found| found.name_bytes() == reference.name_bytes());
    if resolves_back && !git_reads_as_another_name(short) {
        short.to_owned()
    } else {
        branch.to_owned()
    }
}

fn git_reads_as_another_name(short: &str) -> bool {
    let object_id =
        matches!(short.len(), 40 | 64) && short.bytes().all(|byte| byte.is_ascii_hexdigit());
    object_id || short == "-"
}

#[cfg(test)]
mod tests;
