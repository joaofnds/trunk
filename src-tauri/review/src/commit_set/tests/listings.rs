use git2::Oid;
use trunk_git::commit_id::CommitId;
use trunk_git::graph_layout::GraphResult;

use crate::commit_set::{CommitSet, SessionCommit};
use crate::test_history::TestHistory;

pub(super) fn ids(oids: &[Oid]) -> Vec<CommitId> {
    oids.iter().copied().map(CommitId::from).collect()
}

pub(super) fn listed(
    set: &CommitSet,
    history: &TestHistory,
    graph: &GraphResult,
) -> Vec<SessionCommit> {
    set.in_graph_order(graph, &history.repo).unwrap()
}

pub(super) fn oids(listed: &[SessionCommit]) -> Vec<CommitId> {
    listed.iter().map(|commit| commit.oid).collect()
}
