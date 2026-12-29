use std::path::Path;

use rusqlite::Connection;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::markdown::sanitize_heading_text;
use crate::commit_set::CommitSet;
use crate::reviewdb::commits::{self, Member};
use crate::reviewdb::ids::ReviewId;

pub(crate) struct CommitLabels {
    pub commits: Vec<Member>,
    pub snapshots: Vec<CommitId>,
}

impl CommitLabels {
    pub(super) fn read(
        connection: &Connection,
        repo_path: &Path,
        review_id: &ReviewId,
    ) -> Result<Self, TrunkError> {
        Ok(Self {
            commits: commits::list(connection, review_id)?,
            snapshots: CommitSet::read(connection, repo_path, review_id)?.snapshots,
        })
    }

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
