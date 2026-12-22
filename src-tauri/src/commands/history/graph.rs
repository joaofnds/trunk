use serde::Serialize;
use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::graph_input::GraphSnapshot;
use trunk_git::types::GraphCommit;
use ts_rs::TS;

use crate::state::{CommitCache, GraphVersion, OpenRepos, RepoState};

/// Reads a page at `offset` or restores a loaded prefix from the top.
///
/// A targeted page extends through a later visible row with up to `PAGE - 1`
/// following rows. A missing target returns `None` before row hydration.
///
/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses.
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
    through: Option<String>,
    revision: Option<u64>,
    cache: State<'_, CommitCache>,
) -> Result<Option<GraphResponse>, String> {
    let through = through
        .as_deref()
        .map(git2::Oid::from_str)
        .transpose()
        .map_err(|e| TrunkError::new("invalid_oid", e.to_string()).to_json())?;
    cache
        .read_versioned(&path, revision, |graph, version| {
            if let Some(depth) = loaded {
                return Some(GraphResponse::cached(graph, 0, depth.max(PAGE), version));
            }

            let count = match through {
                Some(oid) => (graph.row_of(oid)? + PAGE).saturating_sub(offset).max(PAGE),
                None => PAGE,
            };
            Some(GraphResponse::cached(graph, offset, count, version))
        })
        .map_err(|e| e.to_json())
}

/// Brings the graph up to date and answers its rows, as deep as the `loaded` ones
/// the caller holds.
///
/// Answers `None` when the caller already shows them, at `shown_revision`, since a
/// saved file seldom changes a row and a deep graph is megabytes.
///
/// # Errors
///
/// Answers a failure as the JSON the frontend parses.
#[tauri::command]
pub async fn refresh_commit_graph(
    activity: crate::activity::Activity,
    path: String,
    loaded: usize,
    shown_revision: Option<u64>,
    state: State<'_, RepoState>,
    cache: State<'_, CommitCache>,
    ref_visibility: State<'_, crate::state::RefVisibilityState>,
) -> Result<Option<GraphResponse>, String> {
    let session = cache.capture_session(&path).map_err(|e| e.to_json())?;
    let state_map = state.snapshot();
    refresh_graph_in_session(
        &activity,
        &path,
        Shown {
            rows: loaded,
            revision: shown_revision,
        },
        state_map,
        &cache,
        &ref_visibility,
        session,
    )
    .await
    .map_err(|e| e.to_json())
}

/// The graph a caller has on screen.
struct Shown {
    rows: usize,
    revision: Option<u64>,
}

async fn refresh_graph_in_session(
    activity: &crate::activity::Activity,
    path: &str,
    shown: Shown,
    state_map: OpenRepos,
    cache: &CommitCache,
    ref_visibility: &crate::state::RefVisibilityState,
    session: u64,
) -> Result<Option<GraphResponse>, TrunkError> {
    let rebuild = crate::state::GraphRebuild::new(activity.clone(), cache, ref_visibility);
    let repository = state_map.repository(path)?.clone();
    rebuild
        .refresh_worktree_in_session(path.to_owned(), repository, session)
        .await?;

    cache.read_versioned(path, None, |graph, version| {
        (shown.revision != Some(version.revision))
            .then(|| GraphResponse::cached(graph, 0, shown.rows.max(PAGE), version))
    })
}

/// Record which refs the user has hidden for a repository and rebuild its graph.
///
/// The hidden set is published with the graph for this opening session, so later
/// rebuilds keep the same refs hidden. The frontend persists it to preferences.
///
/// # Errors
///
/// Answers a failure as the JSON the frontend parses.
#[tauri::command]
pub async fn set_ref_visibility(
    activity: crate::activity::Activity,
    path: String,
    visibility: trunk_git::graph_input::RefVisibility,
    loaded: usize,
    state: State<'_, RepoState>,
    cache: State<'_, CommitCache>,
    ref_visibility: State<'_, crate::state::RefVisibilityState>,
) -> Result<GraphResponse, String> {
    let session = cache.capture_session(&path).map_err(|e| e.to_json())?;
    crate::state::GraphRebuild::new(activity, &cache, &ref_visibility)
        .set_visibility_in_session(&path, session, visibility, &state, |graph, version| {
            GraphResponse::cached(graph, 0, loaded.max(PAGE), version)
        })
        .await
        .map_err(|e| e.to_json())
}

#[derive(Debug, Serialize, Clone, TS)]
pub struct GraphResponse {
    pub commits: Vec<GraphCommit>,
    pub max_columns: usize,
    pub revision: u64,
    /// False when the graph may predate a change the watcher reported, which a
    /// refresh brings in.
    pub checked: bool,
}

impl GraphResponse {
    pub(super) fn cached(
        graph: &GraphSnapshot,
        offset: usize,
        count: usize,
        version: GraphVersion,
    ) -> Self {
        let rows = graph.page(offset, count);
        Self {
            commits: rows.commits,
            max_columns: rows.max_columns,
            revision: version.revision,
            checked: version.checked,
        }
    }
}

/// Rows per page. The frontend's own BATCH must match: it decides there whether a
/// short response means the end of history.
pub(super) const PAGE: usize = 200;

#[cfg(test)]
mod tests;
