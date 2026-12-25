use serde::Serialize;
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::write_gate;
use ts_rs::TS;

use super::{commit, prepared_message};
use crate::user_git::{UserGit, refusal};

/// What `merge_branch_begin` did, which the frontend tells apart by `kind`. Each has
/// changed the repository by the time the editor opens.
#[derive(Debug, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MergeBeginResult {
    /// The branch moved forward, with no merge commit and no message to write.
    FastForwarded,
    /// The merge stopped on conflicts, which the operation banner takes from here.
    Conflicts,
    /// A clean merge is staged, and the editor opens on `message`.
    Ready { message: String },
}

/// Start a merge without committing, so the message can be edited first.
///
/// # Errors
///
/// Returns a `git_*` code when libgit2 cannot read the repository, `merge_error`
/// carrying git's own message when `git` will not run or the merge fails, and `io_error`
/// when the merge is staged and its message will not read.
pub fn start(repo: &git2::Repository, branch: &str) -> Result<MergeBeginResult, TrunkError> {
    write_gate::hold_for_git(repo, |repo| merge(repo, &typed_name(repo, branch)))
}

/// Conclude a conflicted merge by committing the resolved tree.
///
/// # Errors
///
/// Returns `merge_error` when the merge has already ended, `git` will not run, or the
/// commit fails.
pub fn conclude(repo: &git2::Repository, message: &str) -> Result<(), TrunkError> {
    write_gate::hold_for_git(repo, |repo| {
        if !is_merging(repo) {
            return Err(TrunkError::new(
                Code::MergeError,
                "The merge has already ended, so nothing was committed.",
            ));
        }

        commit::conclude(repo, message, Code::MergeError)
    })
}

/// Abandon an in-progress merge and restore the previous tree.
///
/// # Errors
///
/// Returns `merge_error` carrying git's own message when `git` will not run or the abort
/// fails.
pub fn abort(repo: &git2::Repository) -> Result<(), TrunkError> {
    write_gate::hold_for_git(repo, |repo| {
        UserGit::in_repository(repo)
            .args(["merge", "--abort"])
            .run(Code::MergeError)
    })
}

/// Fast-forward the checked-out branch to `target`, refusing anything that
/// is not a fast-forward.
///
/// # Errors
///
/// Returns `merge_error` when `git` will not run, and `not_fast_forward` carrying git's own
/// message when the merge is not a fast-forward.
pub fn fast_forward(repo: &git2::Repository, target: CommitId) -> Result<(), TrunkError> {
    write_gate::hold_for_git(repo, |repo| {
        let output = UserGit::in_repository(repo)
            .args(["merge", "--ff-only", "--", &target.to_string()])
            .output()
            .map_err(|e| TrunkError::new(Code::MergeError, e.to_string()))?;
        if !output.status.success() {
            return Err(TrunkError::new(Code::NotFastForward, refusal(&output)));
        }

        Ok(())
    })
}

/// Merge `branch` into HEAD, stopping before the merge commit. Whether a branch strictly
/// ahead gets one is git's to decide, from `merge.ff` and the branch's `mergeOptions`.
fn merge(repo: &git2::Repository, branch: &str) -> Result<MergeBeginResult, TrunkError> {
    let already_merging = is_merging(repo);

    let output = UserGit::in_repository(repo)
        .args(["merge", "--no-commit", "--", branch])
        .output()
        .map_err(|e| TrunkError::new(Code::MergeError, e.to_string()))?;

    let started = !already_merging && is_merging(repo);
    if !output.status.success() {
        // A merge under --no-commit that started and still failed met a conflict. Its
        // index can hold none, when rerere.autoupdate staged the resolutions it knew.
        if started {
            return Ok(MergeBeginResult::Conflicts);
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

fn is_merging(repo: &git2::Repository) -> bool {
    repo.state() == git2::RepositoryState::Merge
}

/// The name a user would type for the reference `branch` names: its short form,
/// when that resolves back to the same reference. Git writes the name it is given
/// into the merge message and the in-progress banner reads it back, so a full
/// `refs/heads/feature` would read "Merge branch 'refs/heads/feature'". A short
/// name another reference shadows, as a tag of the same name does, stays full,
/// because git would merge the tag. So does a short name git reads as something
/// other than a branch: a whole object id names that commit, and `-` names the
/// branch checked out before this one.
fn typed_name(repo: &git2::Repository, branch: &str) -> String {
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
