use git2::Oid;
use trunk_git::commit_id::CommitId;
use trunk_git::graph_layout::GraphResult;

use crate::commit_set::{CommitSet, ReviewCommit};
use crate::test_history::TestHistory;

pub(super) fn ids(oids: &[Oid]) -> Vec<CommitId> {
    oids.iter().copied().map(CommitId::from).collect()
}

pub(super) fn listed(
    set: &CommitSet,
    history: &TestHistory,
    graph: &GraphResult,
) -> Vec<ReviewCommit> {
    set.in_graph_order(graph, &history.repo).unwrap()
}

pub(super) fn oids(listed: &[ReviewCommit]) -> Vec<CommitId> {
    listed.iter().map(|commit| commit.oid).collect()
}
