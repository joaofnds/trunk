use serde::{Deserialize, Serialize};
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use ts_rs::TS;

/// The source ref and tip captured when reading the plan. The ref is the full
/// branch name, or `HEAD` when detached.
#[derive(Debug, Deserialize, PartialEq, Eq, Serialize, TS)]
pub struct RebaseSource {
    pub ref_name: String,
    pub tip_oid: CommitId,
}

pub(super) fn read_rebase_source(
    repo: &git2::Repository,
) -> Result<(RebaseSource, git2::Oid), TrunkError> {
    let head = repo.find_reference("HEAD")?;
    let ref_name = head.symbolic_target()?.unwrap_or("HEAD").to_owned();
    let oid = head.peel_to_commit()?.id();
    Ok((
        RebaseSource {
            ref_name,
            tip_oid: oid.into(),
        },
        oid,
    ))
}

pub(super) fn ensure_rebase_source(
    repo: &git2::Repository,
    expected: &RebaseSource,
) -> Result<git2::Oid, TrunkError> {
    let (actual, oid) = read_rebase_source(repo).map_err(|error| {
        if error.code == Code::GitNotFound {
            stale_todo()
        } else {
            error
        }
    })?;
    if &actual != expected {
        return Err(stale_todo());
    }

    Ok(oid)
}

pub(super) fn stale_todo() -> TrunkError {
    TrunkError::new(
        Code::RebaseTodoStale,
        "The branch changed after the rebase editor opened. Open it again to see the current commits.",
    )
}
