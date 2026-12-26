use git2::Repository;

use crate::commit_id::CommitId;

const LIST: &str = "refs/stash";

/// Takes the stash `oid` out of the list, and answers whether it was there.
///
/// `Repository::stash_drop` takes a position, which another worktree, tab or git can
/// renumber before the drop reaches it, and then drops someone else's stash. This finds
/// the entry under the lock git takes to change the list.
///
/// # Errors
///
/// Returns the git error when another git holds the list or it will not read or write.
pub(crate) fn remove(repo: &Repository, oid: CommitId) -> Result<bool, git2::Error> {
    let mut change = repo.transaction()?;
    change.lock_ref(LIST)?;
    if !repo.reference_has_log(LIST)? {
        return Ok(false);
    }

    let mut entries = repo.reflog(LIST)?;
    let Some(position) = entries.iter().position(|entry| entry.id_new() == oid.oid()) else {
        return Ok(false);
    };

    entries.remove(position, true)?;
    match entries.get(0).map(|newest| newest.id_new()) {
        Some(newest) => change.set_target(LIST, newest, None, "")?,
        None => change.remove(LIST)?,
    }
    change.set_reflog(LIST, entries)?;
    change.commit()?;

    Ok(true)
}

#[cfg(test)]
mod tests;
