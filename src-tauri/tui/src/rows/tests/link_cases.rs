use serde::Deserialize;
use trunk_git::graph_layout::GraphCommit;

use super::graph_rows::{commit, straight};
use crate::rails::Node;
use crate::rows::{nodes, nodes_below_wip};

/// A repository's rows and the links between them, as `link-cases.json` states them for
/// both apps.
#[derive(Debug, Deserialize)]
pub(super) struct LinkCase {
    dirty: bool,
    commits: Vec<CaseCommit>,
    pub(super) links: Vec<CaseLink>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CaseCommit {
    oid: char,
    column: usize,
    color: usize,
    lane_color: Option<usize>,
    #[serde(default)]
    parents: Vec<char>,
    #[serde(default)]
    is_stash: bool,
    #[serde(default)]
    in_head_chain: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub(super) struct CaseLink {
    from: usize,
    to: usize,
    color: usize,
    dashed: bool,
}

impl LinkCase {
    pub(super) fn nodes(&self) -> Vec<Node> {
        let commits: Vec<GraphCommit> = self.commits.iter().map(CaseCommit::commit).collect();

        if self.dirty {
            nodes_below_wip(&commits)
        } else {
            nodes(&commits)
        }
    }
}

impl CaseCommit {
    fn commit(&self) -> GraphCommit {
        GraphCommit {
            edges: self
                .lane_color
                .map(|color| straight(self.column, color))
                .into_iter()
                .collect(),
            is_stash: self.is_stash,
            in_head_chain: self.in_head_chain,
            ..commit(self.oid, self.column, self.color, &self.parents)
        }
    }
}

pub(super) fn links(nodes: &[Node]) -> Vec<CaseLink> {
    nodes
        .iter()
        .enumerate()
        .flat_map(|(from, node)| {
            node.links.iter().map(move |link| CaseLink {
                from,
                to: link.parent_row,
                color: link.color,
                dashed: link.dashed,
            })
        })
        .collect()
}
