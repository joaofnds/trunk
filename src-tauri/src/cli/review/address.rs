use std::io::Write;
use std::path::Path;

use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_review::channel::Channel;
use trunk_review::reviewdb::{Store, now_secs, threads, visible};
use trunk_review::thread_state::ThreadState;

use super::output::print;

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
    let thread = store.write(|transaction| {
        let thread = visible::thread(transaction, canonical, id)?;
        threads::set_state_at_commit(
            transaction,
            canonical,
            &thread.id,
            ThreadState::Addressed,
            Channel::Agent,
            commit,
            now,
        )?;

        Ok(thread)
    })?;

    print(out, &format!("{} claimed as addressed\n", thread.id))
}

fn resolve_commit(repo: &Path, rev: &str) -> Result<CommitId, TrunkError> {
    let repo = git2::Repository::open(repo)?;
    let commit = repo
        .revparse_single(rev)
        .and_then(|object| object.peel_to_commit())
        .map_err(|error| {
            TrunkError::new(
                Code::BadRequest,
                format!("no commit named {rev}: {}", error.message()),
            )
        })?;

    Ok(commit.id().into())
}
