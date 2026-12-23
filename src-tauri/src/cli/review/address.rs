//! `trunk review address`: claim an open thread as addressed.

use super::output::print;
use std::io::Write;
use std::path::Path;
use trunk_git::error::{Code, TrunkError};
use trunk_review::channel::Channel;
use trunk_review::reviewdb::{Store, now_secs, threads, visible};
use trunk_review::thread_state::ThreadState;

/// Claim a visible thread as addressed, on the agent channel.
pub(super) fn address(
    store: &Store,
    canonical: &Path,
    id: &str,
    commit: Option<&str>,
    out: &mut dyn Write,
) -> Result<(), TrunkError> {
    let commit = commit
        .map(|rev| resolve_commit(canonical, rev))
        .transpose()?;

    let now = now_secs();
    let thread = store.write(|tx| {
        let thread = visible::thread(tx, canonical, id)?;
        threads::set_state_at_commit(
            tx,
            canonical,
            &thread.id,
            ThreadState::Addressed,
            Channel::Agent,
            commit.as_deref(),
            now,
        )?;
        Ok(thread)
    })?;

    print(out, &format!("{} claimed as addressed\n", thread.id))
}

/// The full oid of the commit `rev` names in the repo, so the history keeps a
/// name that a later branch move cannot change.
fn resolve_commit(repo: &Path, rev: &str) -> Result<String, TrunkError> {
    let not_found = || TrunkError::new(Code::BadRequest, format!("no commit named {rev}"));
    let repo =
        git2::Repository::open(repo).map_err(|e| TrunkError::new(Code::Io, e.to_string()))?;
    let object = repo.revparse_single(rev).map_err(|_| not_found())?;
    let commit = object.peel_to_commit().map_err(|_| not_found())?;

    Ok(commit.id().to_string())
}
