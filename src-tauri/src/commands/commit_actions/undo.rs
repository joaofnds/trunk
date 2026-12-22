use tauri::{AppHandle, Runtime, State};
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};

use super::head::head_if_still;
use super::on_repository;
use super::reflogged_reset::{REDO_ACTION, UNDO_ACTION, run_reflogged_reset};
use crate::state::{OpenRepos, RepoState};
use crate::types::UndoResult;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn undo_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    expected_head_oid: CommitId,
    app: AppHandle<R>,
) -> Result<UndoResult, TrunkError> {
    on_repository::change(&activity, &app, path, move |repos, path| {
        undo_commit_inner(path, expected_head_oid, repos)
    })
    .await
}

/// Soft-reset HEAD by one commit, returning the commit it took back and where HEAD landed, so
/// a redo can restore that commit onto that position.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `undo_stale` when HEAD is no
/// longer `expected_head_oid`, the commit the user pressed Undo on, `nothing_to_undo` for the
/// initial commit or a HEAD that last moved by something other than a commit,
/// `merge_commit` for a merge, `undo_error` carrying git's own message when
/// the reset fails, and the git error when HEAD or its log will not read.
pub fn undo_commit_inner(
    path: &str,
    expected_head_oid: CommitId,
    state_map: &OpenRepos,
) -> Result<UndoResult, TrunkError> {
    let path_buf = state_map.path_for(path)?;
    state_map.hold_for_git(path, |repo| {
        // An undo queued behind a pull or a commit would otherwise take back the
        // commit that landed meanwhile, not the one the user pressed Undo on.
        let Some(head) = head_if_still(repo, expected_head_oid)? else {
            return Err(TrunkError::new(
                Code::UndoStale,
                "HEAD is no longer the commit Undo was pressed on, so nothing was undone",
            ));
        };

        if head.parent_count() == 0 {
            return Err(TrunkError::new(
                Code::NothingToUndo,
                "Cannot undo the initial commit",
            ));
        }
        if head.parent_count() > 1 {
            return Err(TrunkError::new(
                Code::MergeCommit,
                "Cannot undo a merge commit",
            ));
        }
        if !made_by_a_commit(repo, &head)? {
            return Err(TrunkError::new(
                Code::NothingToUndo,
                "HEAD last moved by something other than a commit, so there is nothing to undo",
            ));
        }

        let undone_oid = head.id().to_string();
        // The parent is where the soft reset below lands HEAD, and the only position
        // a redo of this commit belongs on.
        let head_oid = head.parent_id(0)?.to_string();

        run_reflogged_reset(
            path_buf,
            UNDO_ACTION,
            &["--soft", "HEAD~1"],
            Code::UndoError,
        )?;

        Ok(UndoResult {
            head_oid,
            undone_oid,
        })
    })
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn check_undo_available(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<bool, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        check_undo_available_inner(&path, repos)
    })
    .await
}

/// Whether HEAD is a commit with exactly one parent, made by a commit since HEAD last moved
/// any other way, so it can be undone.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when HEAD's log
/// will not read. An unborn or unreadable HEAD is not an error: it answers false.
pub fn check_undo_available_inner(path: &str, state_map: &OpenRepos) -> Result<bool, TrunkError> {
    let repo = state_map.open(path)?;
    let head = match repo.head() {
        Ok(h) => match h.peel_to_commit() {
            Ok(c) => c,
            Err(_) => return Ok(false),
        },
        Err(_) => return Ok(false),
    };
    Ok(head.parent_count() == 1 && made_by_a_commit(&repo, &head)?)
}

/// Whether `head` was made by a commit since HEAD last moved any other way. Trunk's own
/// undo and redo are steps through those commits, and a reset that left HEAD where it was,
/// as a stash or an unstaging reset is, moved nothing, nor did a rename of the checked-out
/// branch, so the walk passes over them all. A checkout that stays on the commit still
/// moves HEAD to another branch, so it is not one.
fn made_by_a_commit(repo: &git2::Repository, head: &git2::Commit<'_>) -> Result<bool, TrunkError> {
    let reflog = repo.reflog("HEAD")?;
    for (index, entry) in reflog.iter().enumerate() {
        let message = entry.message_bytes().unwrap_or_default();
        if message.starts_with(UNDO_ACTION.as_bytes())
            || message.starts_with(REDO_ACTION.as_bytes())
            || message.starts_with(b"Branch: renamed ")
            || (moves_nothing_in_place(message) && left_head_in_place(&reflog, index))
        {
            continue;
        }
        if !message.starts_with(b"commit: ") {
            return Ok(false);
        }
        if entry.id_new() == head.id() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// A reset moves nothing when it leaves HEAD in place, and neither does libgit2's rename
/// of the checked-out branch, which it logs with no message. Git logs its own rename as
/// `Branch: renamed`, in two entries through a zero id, so the walk names that one apart.
fn moves_nothing_in_place(message: &[u8]) -> bool {
    message.is_empty() || message.starts_with(b"reset: ")
}

/// Whether the entry at `index` left HEAD on the commit the entry before it left HEAD on.
/// The older entry says where that was, since libgit2 logs a rename's old position as zero.
fn left_head_in_place(reflog: &git2::Reflog, index: usize) -> bool {
    let Some(entry) = reflog.get(index) else {
        return false;
    };
    let before = reflog
        .get(index + 1)
        .map_or_else(|| entry.id_old(), |older| older.id_new());
    before == entry.id_new()
}
