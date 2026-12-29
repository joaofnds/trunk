use std::collections::HashMap;

use trunk_git::commit_id::CommitId;
use trunk_git::diff_stat::DiffStat;
use trunk_git::error::TrunkError;
use trunk_git::file_stat::{FileStat, commit_file_stats};
use trunk_git::graph_input::RefVisibility;
use trunk_git::search::{SearchResult, search};
use trunk_lib::commands::history;

use crate::common::context::TestContext;

impl TestContext {
    pub(crate) fn search_commits(&self, query: &str) -> Vec<SearchResult> {
        search(
            self.cache_map.get(self.path()).expect("populate_cache ran"),
            query,
        )
    }

    pub(crate) fn commit_stat(&self, oid: &str) -> Result<Vec<FileStat>, TrunkError> {
        commit_file_stats(&self.repo(), oid.parse()?)
    }

    pub(crate) fn commit_stats_batch(
        &self,
        oids: &[CommitId],
    ) -> Result<HashMap<CommitId, DiffStat>, TrunkError> {
        history::stats_of_commits(self.state_map().repository(self.path()).unwrap(), oids)
    }

    /// Must be called before `search_commits` to have data to search.
    pub(crate) fn populate_cache(&mut self) {
        let repo = self.repo();
        let result =
            trunk_git::graph::snapshot(&repo, &RefVisibility::default()).expect("snapshot failed");
        self.cache_map.seed(&self.path, result);
    }
}
