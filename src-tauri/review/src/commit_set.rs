//! The commits a review is about, as its panel lists them and the graph marks them.

use crate::reviewdb::ids::ReviewId;
use std::collections::HashSet;
use std::path::Path;

use git2::{Oid, Repository};
use rusqlite::Connection;
use serde::Serialize;
use trunk_git::commit;
use trunk_git::error::TrunkError;
use trunk_git::types::{GraphCommit, GraphResult, RefLabel};
use ts_rs::TS;

use crate::reviewdb::{commits, minted, reviews, snapshots};

#[derive(Debug, Default)]
pub struct CommitSet {
    /// Commits someone added to the review.
    pub picked: Vec<String>,
    /// Commits a thread of the review is about, picked or not.
    pub threaded: Vec<String>,
    /// Commits Trunk made to hold uncommitted work under review.
    pub snapshots: Vec<String>,
}

#[derive(Debug, Serialize, Clone, TS)]
pub struct SessionCommit {
    pub oid: String,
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
    /// The commits of the review `review_id` names, else of the repository's active one.
    ///
    /// # Errors
    ///
    /// Returns the store's error when a read fails or `review_id` names no review.
    pub fn read(
        conn: &Connection,
        repo_path: &Path,
        review_id: Option<&ReviewId>,
    ) -> Result<Self, TrunkError> {
        let Some(review) = reviews::requested_or_active(conn, repo_path, review_id)? else {
            return Ok(Self::default());
        };

        let picked = commits::list(conn, &review)?;
        let threaded = commits::threaded(conn, &review)?;

        // The repo holds only its current pair of snapshots, but a thread keeps an older
        // one alive, and the mint record still names it.
        let mut snapshots = snapshots::get(conn, repo_path)?.oids();
        for oid in &threaded {
            if minted::was_minted(conn, repo_path, oid)? {
                snapshots.push(oid.clone());
            }
        }

        Ok(Self {
            picked: picked.into_iter().map(|commit| commit.oid).collect(),
            threaded,
            snapshots,
        })
    }

    /// Every commit of the review, one it both holds and discusses twice.
    pub fn oids(&self) -> impl Iterator<Item = &str> {
        self.picked.iter().chain(&self.threaded).map(String::as_str)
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
        let mut unlisted: HashSet<&str> = self.oids().collect();
        let mut listed = Vec::with_capacity(unlisted.len());

        for commit in &graph.commits {
            if unlisted.remove(commit.oid.as_str()) {
                listed.push(self.drawn(commit));
            }
        }
        for oid in self.oids() {
            if unlisted.remove(oid) {
                listed.push(self.undrawn(oid, repo)?);
            }
        }

        Ok(listed)
    }

    fn drawn(&self, commit: &GraphCommit) -> SessionCommit {
        SessionCommit {
            oid: commit.oid.clone(),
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

    fn undrawn(&self, oid: &str, repo: &Repository) -> Result<SessionCommit, TrunkError> {
        let Some(commit) = commit::find(repo, Oid::from_str(oid)?)? else {
            return Ok(self.gone(oid));
        };

        Ok(SessionCommit {
            summary: commit::summary(&commit),
            author_timestamp: Some(commit.author().when().seconds()),
            exists: true,
            ..self.gone(oid)
        })
    }

    fn gone(&self, oid: &str) -> SessionCommit {
        SessionCommit {
            oid: oid.to_owned(),
            short_oid: format!("{oid:.7}"),
            summary: "(unavailable)".to_owned(),
            is_snapshot: self.snapshots.iter().any(|snapshot| snapshot == oid),
            lane_ref: None,
            color_index: None,
            author_timestamp: None,
            exists: false,
            picked: self.picked.iter().any(|picked| picked == oid),
        }
    }
}

#[cfg(test)]
mod tests;
