use crate::common::context::TestContext;
use std::collections::HashMap;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::graph_input::RefVisibility;
use trunk_git::search::{SearchResult, search};
use trunk_lib::commands::history;
use trunk_lib::diff_stat::DiffStat;

impl TestContext {
    /// Search commits by query string (matches SHA, message, ref, author).
    /// Requires `cache_map` to be populated first via `populate_cache()`.
    pub(crate) fn search_commits(&self, query: &str) -> Vec<SearchResult> {
        search(
            self.cache_map.get(self.path()).expect("populate_cache ran"),
            query,
        )
    }

    pub(crate) fn commit_stat(&self, oid: &str) -> Result<DiffStat, TrunkError> {
        DiffStat::of_commit(&self.repo(), oid.parse()?)
    }

    pub(crate) fn commit_stats_batch(
        &self,
        oids: &[CommitId],
    ) -> Result<HashMap<CommitId, DiffStat>, TrunkError> {
        history::stats_of_commits(self.state_map().repository(self.path()).unwrap(), oids)
    }

    pub(crate) fn wip_diff_stats(&self) -> Result<DiffStat, TrunkError> {
        DiffStat::of_working_tree(&self.repo())
    }

    /// Populate the graph cache by taking a graph snapshot of the test repo.
    /// Must be called before `search_commits` to have data to search.
    pub(crate) fn populate_cache(&mut self) {
        let mut repo = self.repo();
        let result = trunk_git::graph::snapshot(&mut repo, &RefVisibility::default())
            .expect("snapshot failed");
        self.cache_map.seed(&self.path, result);
    }
}
