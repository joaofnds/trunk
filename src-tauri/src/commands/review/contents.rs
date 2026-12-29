use serde::Serialize;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::graph_input::GraphSnapshot;
use trunk_review::commit_set::ReviewCommit;
use trunk_review::contents::StoredContents;
use trunk_review::reviewdb::ids::ReviewId;
use ts_rs::TS;

use super::threads::{Batch, RenderedThread};

#[derive(Debug, Serialize, Clone, TS)]
pub(crate) struct ReviewContents {
    pub review_id: ReviewId,
    pub threads: Vec<RenderedThread>,
    pub commits: Vec<ReviewCommit>,
}

impl ReviewContents {
    /// Rendering takes a while, so the store is read before it and left free.
    pub(super) fn of(
        stored: StoredContents,
        graph: &GraphSnapshot,
        repo: &git2::Repository,
    ) -> Result<Self, TrunkError> {
        let oids = stored.commits.oids();
        let drawn = graph.select(oids.map(CommitId::oid));

        let batch = Batch {
            held: stored.batch_held,
        };

        Ok(Self {
            review_id: stored.review_id,
            commits: stored.commits.in_graph_order(&drawn, repo)?,
            threads: stored
                .threads
                .into_iter()
                .map(|thread| RenderedThread::of(thread, batch))
                .collect(),
        })
    }
}
