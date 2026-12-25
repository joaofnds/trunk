use tauri::State;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::{GraphResponse, PAGE};
use crate::repo_path::RepoPath;
use crate::state::CommitCache;

/// Reads the page at `offset`.
///
/// A page asked for `through` a commit further down extends to it, with up to
/// `PAGE - 1` rows after it, and is `None` where no row holds that commit.
#[tauri::command]
pub(crate) async fn get_commit_graph(
    _activity: crate::activity::Activity,
    path: RepoPath,
    offset: usize,
    through: Option<CommitId>,
    revision: Option<u64>,
    cache: State<'_, CommitCache>,
) -> Result<Option<GraphResponse>, TrunkError> {
    cache.read_versioned(&path, revision, |graph, version| {
        let count = match through {
            Some(commit) => (graph.row_of(commit.oid())? + PAGE)
                .saturating_sub(offset)
                .max(PAGE),
            None => PAGE,
        };

        Some(GraphResponse::cached(graph, offset, count, version))
    })
}

#[cfg(test)]
mod tests;
