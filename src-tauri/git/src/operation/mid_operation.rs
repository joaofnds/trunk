use crate::error::TrunkError;
use crate::operation::in_progress::OperationKind;

/// The operation alone is insufficient: a conflicted stash or autostash restore leaves
/// unmerged paths with none under way.
///
/// # Errors
///
/// Returns the git error when the status walk fails.
pub fn is_mid_operation(repo: &git2::Repository) -> Result<bool, TrunkError> {
    Ok(OperationKind::under_way(repo).is_some() || has_unmerged_paths(repo)?)
}

/// A pull whose autostash restore conflicts exits 0, leaves no rebase directory, and
/// reads `repo.state() == Clean`, so the unmerged paths are the only evidence the pull
/// did not finish the job.
///
/// # Errors
///
/// Returns the git error when the index will not read.
pub fn has_unmerged_paths(repo: &git2::Repository) -> Result<bool, TrunkError> {
    let mut index = repo.index()?;
    index.read(false)?;

    Ok(index.has_conflicts())
}

#[cfg(test)]
mod tests;
