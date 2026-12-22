use git2::BranchType;
use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::TrunkError;

use super::deletions::Deletions;
use super::on_repository;
use super::settings_edit::SettingsEdit;
use crate::state::OpenRepos;

/// # Errors
///
/// Answers a failure as the JSON the frontend parses.
#[tauri::command]
pub async fn restore_branch<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    deletion: u64,
    seen_head_oid: Option<String>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let seen_head = seen_head_oid
        .map(|oid| git2::Oid::from_str(&oid))
        .transpose()
        .map_err(|e| TrunkError::from(e).to_json())?;
    let handle = app.clone();

    on_repository::change(&activity, &app, path, move |repos, path| {
        restore_branch_inner(
            path,
            deletion,
            seen_head,
            &handle.state::<Deletions>(),
            repos,
        )
    })
    .await
}

/// Put back the branch `deletion` took, at the commit it pointed at and with its
/// settings. `seen_head` is where HEAD was when Undo was
/// pressed.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `undo_stale` when HEAD has
/// moved since Undo was pressed, `branch_exists` when a branch made since has taken the
/// name, `restore_missing` when this session made no such delete in `path` or the
/// repository no longer has the commit, and the git error when the branch or its
/// settings will not write.
pub fn restore_branch_inner(
    path: &str,
    deletion: u64,
    seen_head: Option<git2::Oid>,
    deletions: &Deletions,
    state_map: &OpenRepos,
) -> Result<(), TrunkError> {
    let repo = state_map.open(path)?;
    let Some(deleted) = deletions.find(path, deletion) else {
        return Err(TrunkError::new(
            "restore_missing",
            "There is no deleted branch to put back",
        ));
    };
    let name = deleted.name.as_str();

    // Undo chose between this delete and a commit by where HEAD was, so a commit that
    // landed since is the latest thing and this is no longer what Undo meant.
    if head_target(&repo)? != seen_head {
        return Err(TrunkError::new(
            "undo_stale",
            "HEAD has moved since Undo was pressed, so nothing was undone",
        ));
    }
    if repo.find_branch(name, BranchType::Local).is_ok() {
        return Err(name_taken(name));
    }
    let tip = match repo.find_commit(deleted.tip) {
        Ok(tip) => tip,
        Err(error) if error.code() == git2::ErrorCode::NotFound => {
            return Err(TrunkError::new(
                "restore_missing",
                "The commit the deleted branch pointed at is no longer in the repository",
            ));
        }
        Err(error) => return Err(error.into()),
    };

    SettingsEdit::apply(&repo, |edit| {
        edit.clear(name)?;
        edit.add(name, &deleted.settings)?;
        match repo.branch(name, &tip, false) {
            Err(error)
                if matches!(
                    error.code(),
                    git2::ErrorCode::Exists | git2::ErrorCode::Directory
                ) =>
            {
                Err(name_taken(name))
            }
            other => other.map(drop).map_err(TrunkError::from),
        }
    })?;
    deletions.forget(deletion);

    Ok(())
}

/// Where HEAD points, or None while it names a branch with no commit yet.
pub(super) fn head_target(repo: &git2::Repository) -> Result<Option<git2::Oid>, TrunkError> {
    match repo.head() {
        Ok(head) => Ok(head.target()),
        Err(error) if error.code() == git2::ErrorCode::UnbornBranch => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn name_taken(name: &str) -> TrunkError {
    TrunkError::new(
        "branch_exists",
        format!(
            "A branch made since the delete has taken the name '{name}', so the deleted one was not restored"
        ),
    )
}
