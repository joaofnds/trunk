use std::collections::HashMap;
use std::sync::Mutex;

use trunk_git::commit_id::CommitId;

use crate::diff_stat::DiffStat;
use crate::repo_path::RepoPath;

// Lazy per-commit diff-stats for the graph's Diff column.
pub(crate) struct CommitStatsCache(pub Mutex<StatsCache>);

/// The diff stat computed for each commit, per repository.
///
/// A commit's diff never changes, so an entry is never invalidated, only
/// dropped wholesale when its repository closes. Filled lazily by the Diff
/// column and only while that column is visible.
#[derive(Debug, Default)]
pub(crate) struct StatsCache(HashMap<RepoPath, HashMap<CommitId, DiffStat>>);

impl StatsCache {
    /// The stat held for `oid` in `path`, if one has been computed.
    #[must_use]
    pub(crate) fn get(&self, path: &RepoPath, oid: CommitId) -> Option<&DiffStat> {
        self.0.get(path)?.get(&oid)
    }

    /// Store every stat in `stats` against `path`, keeping what is already there.
    pub(crate) fn extend(
        &mut self,
        path: RepoPath,
        stats: impl IntoIterator<Item = (CommitId, DiffStat)>,
    ) {
        self.0.entry(path).or_default().extend(stats);
    }

    /// Drop every stat held for `path`.
    pub(crate) fn forget(&mut self, path: &RepoPath) {
        self.0.remove(path);
    }
}
