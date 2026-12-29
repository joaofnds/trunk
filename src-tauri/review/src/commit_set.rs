mod edit;

pub use edit::{add, add_range, remove};

use std::collections::HashSet;
use std::path::Path;

use git2::Repository;
use rusqlite::Connection;
use serde::Serialize;
use trunk_git::commit;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::graph_layout::{GraphCommit, GraphResult, RefLabel};
use ts_rs::TS;

use crate::reviewdb::ids::ReviewId;
use crate::reviewdb::{commits, minted, snapshots};

#[derive(Debug, Default)]
pub struct CommitSet {
    pub picked: Vec<CommitId>,
    pub threaded: Vec<CommitId>,
    pub snapshots: Vec<CommitId>,
}

#[derive(Debug, Serialize, Clone, TS)]
pub struct ReviewCommit {
    pub oid: CommitId,
    pub short_oid: String,
    pub summary: String,
    pub is_snapshot: bool,
    pub lane_ref: Option<RefLabel>,
    pub color_index: Option<usize>,
    pub author_timestamp: Option<i64>,
    pub exists: bool,
    pub picked: bool,
}

impl CommitSet {
    pub(crate) fn read(
        connection: &Connection,
        repo_path: &Path,
        review: &ReviewId,
    ) -> Result<Self, TrunkError> {
        let picked = commits::list(connection, review)?;
        let threaded = commits::threaded(connection, review)?;

        // The repo holds only its current pair of snapshots, but a thread keeps an older
        // one alive, and the mint record still names it.
        let mut snapshots = snapshots::get(connection, repo_path)?.oids();
        for &oid in &threaded {
            if minted::was_minted(connection, repo_path, oid)? {
                snapshots.push(oid);
            }
        }

        Ok(Self {
            picked: picked.into_iter().map(|commit| commit.oid).collect(),
            threaded,
            snapshots,
        })
    }

    /// One the review both holds and discusses comes twice.
    pub fn oids(&self) -> impl Iterator<Item = CommitId> {
        self.picked.iter().chain(&self.threaded).copied()
    }

    /// # Errors
    ///
    /// Returns the git error when a commit the graph did not draw will not read. One the
    /// repository no longer has is listed as gone.
    pub fn in_graph_order(
        &self,
        graph: &GraphResult,
        repo: &Repository,
    ) -> Result<Vec<ReviewCommit>, TrunkError> {
        let mut unlisted: HashSet<CommitId> = self.oids().collect();
        let mut listed = Vec::with_capacity(unlisted.len());

        for commit in &graph.commits {
            if unlisted.remove(&commit.oid) {
                listed.push(self.drawn(commit));
            }
        }
        for oid in self.oids() {
            if unlisted.remove(&oid) {
                listed.push(self.undrawn(oid, repo)?);
            }
        }

        Ok(listed)
    }

    fn drawn(&self, commit: &GraphCommit) -> ReviewCommit {
        ReviewCommit {
            oid: commit.oid,
            short_oid: commit.short_oid.clone(),
            summary: commit.summary.clone(),
            is_snapshot: self.snapshots.contains(&commit.oid),
            lane_ref: commit.lane_ref.clone(),
            color_index: Some(commit.color_index),
            author_timestamp: Some(commit.author_timestamp),
            exists: true,
            picked: self.picked.contains(&commit.oid),
        }
    }

    fn undrawn(&self, oid: CommitId, repo: &Repository) -> Result<ReviewCommit, TrunkError> {
        let Some(commit) = commit::find(repo, oid.oid())? else {
            return Ok(self.gone(oid));
        };

        Ok(ReviewCommit {
            summary: commit::summary(&commit),
            author_timestamp: Some(commit.author().when().seconds()),
            exists: true,
            ..self.gone(oid)
        })
    }

    fn gone(&self, oid: CommitId) -> ReviewCommit {
        ReviewCommit {
            oid,
            short_oid: oid.short(),
            summary: "(unavailable)".to_owned(),
            is_snapshot: self.snapshots.contains(&oid),
            lane_ref: None,
            color_index: None,
            author_timestamp: None,
            exists: false,
            picked: self.picked.contains(&oid),
        }
    }
}

#[cfg(test)]
mod tests;
