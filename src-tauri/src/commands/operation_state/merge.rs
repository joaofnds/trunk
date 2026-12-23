use tauri::{AppHandle, Runtime, State};
use trunk_git::error::{Code, TrunkError};
use ts_rs::TS;

use super::on_repository;
use crate::commands::commit::conclude_with_message;
use crate::state::{OpenRepos, RepoState};
use crate::user_git::{UserGit, refusal};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn merge_branch_begin<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    branch: String,
    app: AppHandle<R>,
) -> Result<MergeBeginResult, TrunkError> {
    on_repository::change_among_open(&activity, &app, path, move |repos, path| {
        merge_branch_begin_inner(path, &branch, repos)
    })
    .await
}

/// What `merge_branch_begin` did, which the frontend tells apart by `kind`. Each has
/// changed the repository by the time the editor opens.
#[derive(Debug, serde::Serialize, TS)]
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
/// Returns `not_open` when `path` names no open repository, a `git_*` code when libgit2 cannot
/// open the repository or read its graph, and `merge_error` carrying git's own message when
/// `git` will not run or the merge fails.
pub fn merge_branch_begin_inner(
    path: &str,
    branch: &str,
    state_map: &OpenRepos,
) -> Result<MergeBeginResult, TrunkError> {
    state_map.hold_for_git(path, |repo| start_merge(repo, &typed_name(repo, branch)))
}

/// Merge `branch` into HEAD, fast-forwarding when it can and otherwise stopping
/// before the merge commit.
fn start_merge(repo: &git2::Repository, branch: &str) -> Result<MergeBeginResult, TrunkError> {
    let work_tree = repo.workdir().ok_or_else(|| {
        TrunkError::new(
            Code::MergeError,
            "A bare repository has no work tree to merge into",
        )
    })?;

    // 1. Probe fast-forward. `--ff-only` succeeds silently on an
    //    ff-able or already-up-to-date merge (no MERGE_HEAD, no merge commit) and
    //    fails clean on a non-ff merge (exit 128, MERGE_HEAD absent, tree clean).
    let probe = UserGit::in_dir(work_tree)
        .args(["merge", "--ff-only", "--", branch])
        .output()
        .map_err(|e| TrunkError::new(Code::MergeError, e.to_string()))?;
    if probe.status.success() {
        return Ok(MergeBeginResult::FastForwarded);
    }

    let already_merging = repo.state() == git2::RepositoryState::Merge;

    // 2. Non-ff: branches are now provably divergent (the ff probe left the tree
    //    clean), so --no-commit creates a real merge. --no-ff is unnecessary.
    let output = UserGit::in_dir(work_tree)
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

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn get_merge_message(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<Option<String>, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        get_merge_message_inner(&path, repos)
    })
    .await
}

/// The message git prepared for an in-progress merge, if there is one.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository. A missing `MERGE_MSG` is not an
/// error: it answers `None`.
pub fn get_merge_message_inner(
    path: &str,
    state_map: &OpenRepos,
) -> Result<Option<String>, TrunkError> {
    let repo = state_map.open(path)?;
    // Verbatim read — `# Conflicts:` lines are stripped at commit time via
    // --cleanup=strip, never here.
    Ok(std::fs::read_to_string(repo.path().join("MERGE_MSG")).ok())
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn merge_continue<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    message: Option<String>,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change_among_open(&activity, &app, path, move |repos, path| {
        merge_continue_inner(path, message.as_deref(), repos)
    })
    .await
}

/// Conclude a conflicted merge by committing the resolved tree.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and `merge_error` when no message
/// was supplied, `git` will not run, or the commit fails.
pub fn merge_continue_inner(
    path: &str,
    message: Option<&str>,
    state_map: &OpenRepos,
) -> Result<(), TrunkError> {
    let path_buf = state_map.path_for(path)?;
    state_map.hold_for_git(path, |_| {
        // The editor flow always supplies a message (frontend aborts on null and
        // never invokes). --cleanup=strip drops git's `# Conflicts:` comment block
        // so conflicted-merge bodies stay clean.
        let msg = message.ok_or_else(|| {
            TrunkError::new(Code::MergeError, "merge_continue requires a commit message")
        })?;
        conclude_with_message(path_buf, msg, Code::MergeError)
    })
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn merge_abort<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change_among_open(&activity, &app, path, move |repos, path| {
        merge_abort_inner(path, repos)
    })
    .await
}

/// Abandon an in-progress merge and restore the previous tree.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and `merge_error` carrying git's
/// own message when `git` will not run or the abort fails.
pub fn merge_abort_inner(path: &str, state_map: &OpenRepos) -> Result<(), TrunkError> {
    let path_buf = state_map.path_for(path)?;
    state_map.hold_for_git(path, |_| {
        UserGit::in_dir(path_buf)
            .args(["merge", "--abort"])
            .run(Code::MergeError)
    })
}

#[cfg(test)]
mod tests;
