use tauri::State;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::{GraphResponse, PAGE};
use crate::state::CommitCache;

/// Reads a page at `offset` or restores a loaded prefix from the top.
///
/// A targeted page extends through a later visible row with up to `PAGE - 1`
/// following rows. A missing target returns `None` before row hydration.
///
/// # Errors
///
/// Returns the inner error, which is what the frontend parses.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn get_commit_graph(
    _activity: crate::activity::Activity,
    path: String,
    offset: usize,
    loaded: Option<usize>,
    through: Option<CommitId>,
    revision: Option<u64>,
    cache: State<'_, CommitCache>,
) -> Result<Option<GraphResponse>, TrunkError> {
    cache.read_versioned(&path, revision, |graph, version| {
        if let Some(depth) = loaded {
            return Some(GraphResponse::cached(graph, 0, depth.max(PAGE), version));
        }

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
