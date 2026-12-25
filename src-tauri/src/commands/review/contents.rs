use serde::Serialize;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::graph_input::GraphSnapshot;
use trunk_review::commit_set::SessionCommit;
use trunk_review::contents::StoredContents;
use trunk_review::reviewdb::ids::ReviewId;
use ts_rs::TS;

use super::threads::RenderedThread;

/// What one review holds.
#[derive(Debug, Serialize, Clone, TS)]
pub(crate) struct ReviewContents {
    pub review_id: ReviewId,
    pub threads: Vec<RenderedThread>,
    /// In graph order.
    pub commits: Vec<SessionCommit>,
}

impl ReviewContents {
    /// `stored` with its comments rendered, and each commit as `graph` draws it, or as
    /// `repo` holds it where the graph does not. Rendering takes a while, so the store is
    /// read before it and left free.
    pub(super) fn of(
        stored: StoredContents,
        graph: &GraphSnapshot,
        repo: &git2::Repository,
    ) -> Result<Self, TrunkError> {
        let oids = stored.commits.oids();
        let drawn = graph.select(oids.map(CommitId::oid));

        Ok(Self {
            review_id: stored.review_id,
            commits: stored.commits.in_graph_order(&drawn, repo)?,
            threads: stored
                .threads
                .into_iter()
                .map(|thread| RenderedThread::of(thread, stored.batch_held))
                .collect(),
        })
    }
}
