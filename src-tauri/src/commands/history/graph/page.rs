use tauri::State;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::{GraphResponse, PAGE};
use crate::repo_path::RepoPath;
use crate::state::{GraphRevision, PublishedGraphs};

/// A page asked for `through` a commit further down extends to it, with up to `PAGE - 1`
/// rows after it, and is `None` where no row holds that commit.
#[tauri::command]
pub(crate) async fn get_commit_graph(
    _activity: crate::activity::Activity,
    path: RepoPath,
    offset: usize,
    through: Option<CommitId>,
    revision: Option<GraphRevision>,
    cache: State<'_, PublishedGraphs>,
) -> Result<Option<GraphResponse>, TrunkError> {
    let shown = revision.map_or_else(
        || cache.versioned(&path),
        |revision| cache.at_revision(&path, revision),
    )?;
    let count = if let Some(commit) = through {
        let Some(row) = shown.graph.row_of(commit.oid()) else {
            return Ok(None);
        };

        (row + PAGE).saturating_sub(offset).max(PAGE)
    } else {
        PAGE
    };

    Ok(Some(GraphResponse::cached(&shown, offset, count)))
}

#[cfg(test)]
mod tests;
