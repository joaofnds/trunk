use std::collections::HashMap;
use std::sync::Mutex;

use trunk_git::commit_id::CommitId;

use crate::repo_path::RepoPath;
use trunk_git::diff_stat::DiffStat;

pub(crate) struct CommitStatsCache(pub Mutex<StatsCache>);

/// A commit's diff never changes, so an entry is never invalidated, only dropped when its
/// repository closes.
#[derive(Debug, Default)]
pub(crate) struct StatsCache(HashMap<RepoPath, HashMap<CommitId, DiffStat>>);

impl StatsCache {
    #[must_use]
    pub(crate) fn get(&self, path: &RepoPath, oid: CommitId) -> Option<&DiffStat> {
        self.0.get(path)?.get(&oid)
    }

    pub(crate) fn extend(
        &mut self,
        path: RepoPath,
        stats: impl IntoIterator<Item = (CommitId, DiffStat)>,
    ) {
        self.0.entry(path).or_default().extend(stats);
    }

    pub(crate) fn forget(&mut self, path: &RepoPath) {
        self.0.remove(path);
    }
}
