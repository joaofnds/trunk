//! What the document calls each commit a comment names.

use crate::reviewdb::commits::{self, ReviewCommit};
use crate::reviewdb::ids::ReviewId;
use crate::reviewdb::snapshots::{self, RepoSnapshots};
use rusqlite::Connection;
use std::path::Path;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

pub(crate) struct CommitLabels {
    /// The review's commits, each with the subject it was added under. Stored,
    /// not resolved: a snapshot commit gc has collected keeps its label, and the
    /// CLI needs no repository.
    pub commits: Vec<ReviewCommit>,
    pub snapshots: RepoSnapshots,
}

impl CommitLabels {
    pub(super) fn read(
        conn: &Connection,
        repo_path: &Path,
        review_id: &ReviewId,
    ) -> Result<Self, TrunkError> {
        Ok(Self {
            commits: commits::list(conn, review_id)?,
            snapshots: snapshots::get(conn, repo_path)?,
        })
    }

    /// The commit's subject. A current snapshot is named as one, since its own
    /// subject is a raw timestamp, and a row from before subjects were stored
    /// says it has none.
    pub(super) fn subject(&self, oid: CommitId) -> &str {
        if self.snapshots.working_tree_snapshot == Some(oid) {
            return "(uncommitted changes in the working tree, not a real commit)";
        }

        if self.snapshots.index_snapshot == Some(oid) {
            return "(staged changes, not a real commit)";
        }

        self.commits
            .iter()
            .find(|commit| commit.oid == oid)
            .map(|commit| commit.subject.as_str())
            .filter(|subject| !subject.is_empty())
            .unwrap_or("(no subject)")
    }
}

#[cfg(test)]
mod tests;
