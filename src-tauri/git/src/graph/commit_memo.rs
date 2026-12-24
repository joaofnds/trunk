use std::sync::Arc;

use git2::Oid;

use super::grafts::GraftMemo;
use crate::commit::{Signature, body, summary};
use crate::error::TrunkError;
use crate::graph_input::CommitFacts;
use crate::oid_map::OidMap;

/// What one open repository's captures have read, so each reads only what the last did not.
///
/// Every command opens a repository handle of its own, and a fresh handle has an empty
/// object cache, so without a memo every capture reads the whole history again.
///
/// Whoever holds the repository open holds its memo, and dropping the memo is what frees
/// the commits, so a capture still running when the repository closes keeps nothing alive.
#[derive(Debug, Default)]
pub struct CommitMemo(pub(super) GraftMemo<WalkedCommits>);

pub(super) type WalkedCommits = OidMap<Arc<WalkedCommit>>;

/// Everything a capture reads from one commit. A commit never changes, so what one
/// capture read answers every later capture of the same repository, for as long as the
/// graft files it was read under stay as they were.
pub(super) struct WalkedCommit {
    pub(super) parents: Vec<Oid>,
    pub(super) committer_time: i64,
    pub(super) facts: Arc<CommitFacts>,
}

impl WalkedCommit {
    pub(super) fn read(repo: &git2::Repository, oid: Oid) -> Result<Arc<Self>, TrunkError> {
        let commit = repo.find_commit(oid)?;
        let author = Signature::of(&commit.author());
        let facts = CommitFacts {
            summary: summary(&commit),
            body: body(&commit),
            author_name: author.name,
            author_email: author.email,
            author_timestamp: author.time,
        };

        Ok(Arc::new(Self {
            parents: commit.parent_ids().collect(),
            committer_time: commit.time().seconds(),
            facts: Arc::new(facts),
        }))
    }
}
