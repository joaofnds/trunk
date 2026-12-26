mod page;
mod prefix;
mod refresh;
mod visibility;

use serde::Serialize;
use trunk_git::graph_layout::GraphCommit;
use ts_rs::TS;

use crate::state::{GraphRevision, VersionedGraph};

pub(crate) use page::*;
pub(crate) use prefix::*;
pub(crate) use refresh::*;
pub(crate) use visibility::*;

#[derive(Debug, Serialize, Clone, TS)]
pub struct GraphResponse {
    pub commits: Vec<GraphCommit>,
    pub has_more: bool,
    pub max_columns: usize,
    pub revision: GraphRevision,
    /// False when the graph may predate a change the watcher reported, which a
    /// refresh brings in.
    pub checked: bool,
}

impl GraphResponse {
    fn prefix(shown: &VersionedGraph, loaded: usize) -> Self {
        Self::cached(shown, 0, loaded.max(PAGE))
    }

    fn cached(shown: &VersionedGraph, offset: usize, limit: usize) -> Self {
        let rows = shown.graph.page(offset, limit);
        let below = offset.saturating_add(rows.commits.len());

        Self {
            has_more: below < shown.graph.oids().len(),
            commits: rows.commits,
            max_columns: rows.max_columns,
            revision: shown.revision,
            checked: shown.checked,
        }
    }
}

pub(super) const PAGE: usize = 200;

#[cfg(test)]
mod tests;
