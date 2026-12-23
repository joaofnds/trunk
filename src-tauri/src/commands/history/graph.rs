mod page;
mod refresh;
mod visibility;

use serde::Serialize;
use trunk_git::graph_input::GraphSnapshot;
use trunk_git::types::GraphCommit;
use ts_rs::TS;

use crate::state::GraphVersion;

pub use page::*;
pub use refresh::*;
pub use visibility::*;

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
    fn cached(graph: &GraphSnapshot, offset: usize, count: usize, version: GraphVersion) -> Self {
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
