use serde::Serialize;
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::write_gate;
use ts_rs::TS;

use super::commit;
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
/// Returns a `git_*` code when libgit2 cannot read the repository, and `merge_error`
/// carrying git's own message when `git` will not run or the merge fails.
pub fn start(repo: &git2::Repository, branch: &str) -> Result<MergeBeginResult, TrunkError> {
    write_gate::hold_for_git(repo, |repo| merge(repo, &typed_name(repo, branch)))
}

/// The message git prepared for a merge in progress, `# Conflicts:` lines included, which
/// the commit strips. `None` when there is no message.
#[must_use]
pub fn message(repo: &git2::Repository) -> Option<String> {
    std::fs::read_to_string(repo.path().join("MERGE_MSG")).ok()
}

/// Conclude a conflicted merge by committing the resolved tree.
///
/// # Errors
///
/// Returns `merge_error` when `git` will not run, or the commit fails.
pub fn conclude(repo: &git2::Repository, message: &str) -> Result<(), TrunkError> {
    write_gate::hold_for_git(repo, |repo| {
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

/// Merge `branch` into HEAD, fast-forwarding when it can and otherwise stopping
/// before the merge commit.
fn merge(repo: &git2::Repository, branch: &str) -> Result<MergeBeginResult, TrunkError> {
    // 1. Probe fast-forward. `--ff-only` succeeds silently on an
    //    ff-able or already-up-to-date merge (no MERGE_HEAD, no merge commit) and
    //    fails clean on a non-ff merge (exit 128, MERGE_HEAD absent, tree clean).
    let probe = UserGit::in_repository(repo)
        .args(["merge", "--ff-only", "--", branch])
        .output()
        .map_err(|e| TrunkError::new(Code::MergeError, e.to_string()))?;
    if probe.status.success() {
        return Ok(MergeBeginResult::FastForwarded);
    }

    let already_merging = repo.state() == git2::RepositoryState::Merge;

    // 2. Non-ff: branches are now provably divergent (the ff probe left the tree
    //    clean), so --no-commit creates a real merge. --no-ff is unnecessary.
    let output = UserGit::in_repository(repo)
        .args(["merge", "--no-commit", "--", branch])
        .output()
        .map_err(|e| TrunkError::new(Code::MergeError, e.to_string()))?;

    if !output.status.success() {
        // A merge under --no-commit that started and still failed met a conflict. Its
        // index can hold none, when rerere.autoupdate staged the resolutions it knew.
        let started = !already_merging && repo.state() == git2::RepositoryState::Merge;
        if started {
            return Ok(MergeBeginResult::Conflicts);
        }
        return Err(TrunkError::new(Code::MergeError, refusal(&output)));
    }

    // Clean non-ff merge staged: read the default message git wrote verbatim.
    let message = std::fs::read_to_string(repo.path().join("MERGE_MSG"))
        .map_err(|e| TrunkError::new(Code::MergeError, e.to_string()))?;
    Ok(MergeBeginResult::Ready { message })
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
