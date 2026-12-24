mod page;
mod refresh;
mod visibility;

use serde::Serialize;
use trunk_git::graph_input::GraphSnapshot;
use trunk_git::types::GraphCommit;
use ts_rs::TS;

use crate::state::GraphVersion;

pub(crate) use page::*;
pub(crate) use refresh::*;
pub(crate) use visibility::*;

#[derive(Debug, Serialize, Clone, TS)]
pub struct GraphResponse {
    pub commits: Vec<GraphCommit>,
    /// Whether the graph holds rows below `commits`.
    pub has_more: bool,
    pub max_columns: usize,
    pub revision: u64,
    /// False when the graph may predate a change the watcher reported, which a
    /// refresh brings in.
    pub checked: bool,
}

impl GraphResponse {
    fn cached(graph: &GraphSnapshot, offset: usize, count: usize, version: GraphVersion) -> Self {
        let rows = graph.page(offset, count);
        let below = offset.saturating_add(rows.commits.len());

        Self {
            has_more: below < graph.oids().len(),
            commits: rows.commits,
            max_columns: rows.max_columns,
            revision: version.revision,
            checked: version.checked,
        }
    }
}

/// Rows per page.
pub(super) const PAGE: usize = 200;

#[cfg(test)]
mod tests;
