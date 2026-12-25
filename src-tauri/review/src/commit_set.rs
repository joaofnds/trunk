//! The commits a review is about, as its panel lists them and the graph marks them.

use crate::reviewdb::ids::ReviewId;
use std::collections::HashSet;
use std::path::Path;

use git2::Repository;
use rusqlite::Connection;
use serde::Serialize;
use trunk_git::commit;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::types::{GraphCommit, GraphResult, RefLabel};
use ts_rs::TS;

use crate::reviewdb::{commits, minted, snapshots};

#[derive(Debug, Default)]
pub struct CommitSet {
    /// Commits someone added to the review.
    pub picked: Vec<CommitId>,
    /// Commits a thread of the review is about, picked or not.
    pub threaded: Vec<CommitId>,
    /// Commits Trunk made to hold uncommitted work under review.
    pub snapshots: Vec<CommitId>,
}

#[derive(Debug, Serialize, Clone, TS)]
pub struct SessionCommit {
    pub oid: CommitId,
    pub short_oid: String,
    pub summary: String,
    /// True for a commit Trunk made to hold uncommitted work.
    pub is_snapshot: bool,
    /// The ref naming the line of history the graph drew this commit on, so the
    /// panel can gather a review's commits by branch. None off the graph.
    pub lane_ref: Option<RefLabel>,
    /// The graph's lane colour for this commit. None off the graph.
    pub color_index: Option<usize>,
    pub author_timestamp: Option<i64>,
    /// False when the repository no longer has the commit at all.
    pub exists: bool,
    /// True when someone added the commit to the review; false for a commit
    /// that is in it only because a thread was left on it.
    pub picked: bool,
}

impl CommitSet {
    /// The commits of `review`, which is one of the repository's.
    pub(crate) fn read(
        conn: &Connection,
        repo_path: &Path,
        review: &ReviewId,
    ) -> Result<Self, TrunkError> {
        let picked = commits::list(conn, review)?;
        let threaded = commits::threaded(conn, review)?;

        // The repo holds only its current pair of snapshots, but a thread keeps an older
        // one alive, and the mint record still names it.
        let mut snapshots = snapshots::get(conn, repo_path)?.oids();
        for &oid in &threaded {
            if minted::was_minted(conn, repo_path, oid)? {
                snapshots.push(oid);
            }
        }

        Ok(Self {
            picked: picked.into_iter().map(|commit| commit.oid).collect(),
            threaded,
            snapshots,
        })
    }

    /// Every commit of the review, one it both holds and discusses twice.
    pub fn oids(&self) -> impl Iterator<Item = CommitId> {
        self.picked.iter().chain(&self.threaded).copied()
    }

    /// The commits `graph` drew in its order, then the ones it did not.
    ///
    /// # Errors
    ///
    /// Returns the git error when a commit the graph did not draw will not read. One the
    /// repository no longer has is listed as gone.
    pub fn in_graph_order(
        &self,
        graph: &GraphResult,
        repo: &Repository,
    ) -> Result<Vec<SessionCommit>, TrunkError> {
        let mut unlisted: HashSet<CommitId> = self.oids().collect();
        let mut listed = Vec::with_capacity(unlisted.len());

        for commit in &graph.commits {
            let oid = commit.oid.parse()?;
            if unlisted.remove(&oid) {
                listed.push(self.drawn(oid, commit));
            }
        }
        for oid in self.oids() {
            if unlisted.remove(&oid) {
                listed.push(self.undrawn(oid, repo)?);
            }
        }

        Ok(listed)
    }

    fn drawn(&self, oid: CommitId, commit: &GraphCommit) -> SessionCommit {
        SessionCommit {
            oid,
            short_oid: oid.short(),
            summary: commit.summary.clone(),
            is_snapshot: self.snapshots.contains(&oid),
            lane_ref: commit.lane_ref.clone(),
            color_index: Some(commit.color_index),
            author_timestamp: Some(commit.author_timestamp),
            exists: true,
            picked: self.picked.contains(&oid),
        }
    }

    fn undrawn(&self, oid: CommitId, repo: &Repository) -> Result<SessionCommit, TrunkError> {
        let Some(commit) = commit::find(repo, oid.oid())? else {
            return Ok(self.gone(oid));
        };

        Ok(SessionCommit {
            summary: commit::summary(&commit),
            author_timestamp: Some(commit.author().when().seconds()),
            exists: true,
            ..self.gone(oid)
        })
    }

    fn gone(&self, oid: CommitId) -> SessionCommit {
        SessionCommit {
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
