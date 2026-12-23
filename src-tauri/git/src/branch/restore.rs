use git2::BranchType;

use crate::branch_name::BranchName;
use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};
use crate::repository::head_target;

use super::deletions::Deletions;
use super::settings_edit::SettingsEdit;

/// Put back the branch `deletion` took, at the commit it pointed at and with its settings.
/// `seen_head` is where HEAD was when Undo was pressed.
///
/// # Errors
///
/// Returns `undo_stale` when HEAD has moved since Undo was pressed, `branch_exists` when a
/// branch made since has taken the name, `restore_missing` when this session made no such
/// delete in `repo` or the repository no longer has the commit, and the git error when the
/// branch or its settings will not write.
pub fn restore(
    repo: &git2::Repository,
    deletion: u64,
    seen_head: Option<CommitId>,
    deletions: &Deletions,
) -> Result<(), TrunkError> {
    let Some(deleted) = deletions.find(repo, deletion) else {
        return Err(TrunkError::new(
            Code::RestoreMissing,
            "There is no deleted branch to put back",
        ));
    };
    let name = &deleted.name;

    // Undo chose between this delete and a commit by where HEAD was, so a commit that
    // landed since is the latest thing and this is no longer what Undo meant.
    if head_target(repo)? != seen_head {
        return Err(TrunkError::new(
            Code::UndoStale,
            "HEAD has moved since Undo was pressed, so nothing was undone",
        ));
    }
    if repo.find_branch(name.as_str(), BranchType::Local).is_ok() {
        return Err(name_taken(name));
    }
    let tip = match repo.find_commit(deleted.tip.oid()) {
        Ok(tip) => tip,
        Err(error) if error.code() == git2::ErrorCode::NotFound => {
            return Err(TrunkError::new(
                Code::RestoreMissing,
                "The commit the deleted branch pointed at is no longer in the repository",
            ));
        }
        Err(error) => return Err(error.into()),
    };

    SettingsEdit::apply(repo, |edit| {
        edit.clear(name)?;
        edit.add(name, &deleted.settings)?;
        match repo.branch(name.as_str(), &tip, false) {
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

fn name_taken(name: &BranchName) -> TrunkError {
    TrunkError::new(
        Code::BranchExists,
        format!(
            "A branch made since the delete has taken the name '{name}', so the deleted one was not restored"
        ),
    )
}
