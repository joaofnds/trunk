//! Follows the GUI's `active-lanes.ts`.

use std::collections::HashMap;

use trunk_git::commit_id::CommitId;
use trunk_git::graph_layout::GraphCommit;

use crate::rails::{Link, Marker, Node};

const WIP_ROWS: usize = 1;

#[must_use]
pub(crate) fn nodes(commits: &[GraphCommit]) -> Vec<Node> {
    commit_nodes(commits, 0)
}

#[must_use]
pub(crate) fn nodes_below_wip(commits: &[GraphCommit]) -> Vec<Node> {
    let mut nodes = vec![wip_node(commits)];
    nodes.extend(commit_nodes(commits, WIP_ROWS));

    nodes
}

fn commit_nodes(commits: &[GraphCommit], rows_above: usize) -> Vec<Node> {
    let row_of: HashMap<CommitId, usize> = commits
        .iter()
        .enumerate()
        .map(|(index, commit)| (commit.oid, index + rows_above))
        .collect();

    let mut nodes = Vec::with_capacity(commits.len());
    for commit in commits {
        let links = commit
            .parent_oids
            .iter()
            .filter_map(|parent| {
                let parent_row = *row_of.get(parent)?;
                let parent_commit = &commits[parent_row - rows_above];

                Some(Link {
                    parent_row,
                    color: Edge {
                        child: commit,
                        parent: parent_commit,
                    }
                    .color(),
                    dashed: commit.is_stash,
                })
            })
            .collect();

        nodes.push(Node {
            column: commit.column,
            color: commit.color_index,
            marker: marker(commit),
            links,
        });
    }

    nodes
}

fn wip_node(commits: &[GraphCommit]) -> Node {
    let head = commits
        .iter()
        .enumerate()
        .find(|(_, commit)| commit.in_head_chain);

    let Some((index, head)) = head else {
        return Node {
            column: 0,
            color: 0,
            marker: Marker::Wip,
            links: Vec::new(),
        };
    };

    Node {
        column: head.column,
        color: head.color_index,
        marker: Marker::Wip,
        links: vec![Link {
            parent_row: index + WIP_ROWS,
            color: head.color_index,
            dashed: true,
        }],
    }
}

const fn marker(commit: &GraphCommit) -> Marker {
    if commit.is_stash {
        Marker::Stash
    } else if commit.is_merge {
        Marker::Merge
    } else {
        Marker::Commit
    }
}

struct Edge<'a> {
    child: &'a GraphCommit,
    parent: &'a GraphCommit,
}

impl Edge<'_> {
    fn color(&self) -> usize {
        let Self { child, parent } = self;

        if child.column == parent.column {
            child
                .edges
                .iter()
                .find(|edge| edge.from_column == child.column && edge.to_column == child.column)
                .map_or(child.color_index, |edge| edge.color_index)
        } else if child.is_merge {
            parent.color_index
        } else {
            child.color_index
        }
    }
}

#[cfg(test)]
mod tests;
