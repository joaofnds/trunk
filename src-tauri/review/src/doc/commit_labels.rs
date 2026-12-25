//! What the document calls each commit a comment names.

use super::markdown::sanitize_heading_text;
use crate::commit_set::CommitSet;
use crate::reviewdb::commits::{self, ReviewCommit};
use crate::reviewdb::ids::ReviewId;
use rusqlite::Connection;
use std::path::Path;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

pub(crate) struct CommitLabels {
    /// The review's commits, each with the subject it was added under. Stored,
    /// not resolved, since the CLI needs no repository.
    pub commits: Vec<ReviewCommit>,
    /// The commits Trunk made to hold uncommitted work.
    pub snapshots: Vec<CommitId>,
}

impl CommitLabels {
    pub(super) fn read(
        conn: &Connection,
        repo_path: &Path,
        review_id: &ReviewId,
    ) -> Result<Self, TrunkError> {
        Ok(Self {
            commits: commits::list(conn, review_id)?,
            snapshots: CommitSet::read(conn, repo_path, review_id)?.snapshots,
        })
    }

    /// The commit's short hash, and its subject where the store has one.
    pub(super) fn name(&self, oid: CommitId) -> String {
        let short = oid.short();

        match self.subject(oid) {
            Some(subject) => format!("{short} -- {}", sanitize_heading_text(subject)),
            None => short,
        }
    }

    fn subject(&self, oid: CommitId) -> Option<&str> {
        if self.snapshots.contains(&oid) {
            return Some("(uncommitted changes, not a real commit)");
        }

        self.commits
            .iter()
            .find(|commit| commit.oid == oid)
            .map(|commit| commit.subject.as_str())
            .filter(|subject| !subject.is_empty())
    }
}

#[cfg(test)]
mod tests;
