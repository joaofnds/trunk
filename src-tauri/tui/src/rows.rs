//! trunk-git's laid-out commits as rail nodes, following the GUI's `active-lanes.ts`.

use std::collections::HashMap;

use trunk_git::commit_id::CommitId;
use trunk_git::graph_layout::GraphCommit;

use crate::rails::{Link, Marker, Node};

#[must_use]
pub(crate) fn nodes(commits: &[GraphCommit], worktree_dirty: bool) -> Vec<Node> {
    let wip_rows = usize::from(worktree_dirty);
    let row_of: HashMap<CommitId, usize> = commits
        .iter()
        .enumerate()
        .map(|(index, commit)| (commit.oid, index + wip_rows))
        .collect();

    let mut nodes = Vec::with_capacity(commits.len() + wip_rows);
    if worktree_dirty {
        nodes.push(wip_node(commits, wip_rows));
    }

    for commit in commits {
        let links = commit
            .parent_oids
            .iter()
            .filter_map(|parent| {
                let parent_row = *row_of.get(parent)?;
                let parent_commit = &commits[parent_row - wip_rows];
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

fn wip_node(commits: &[GraphCommit], wip_rows: usize) -> Node {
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
            parent_row: index + wip_rows,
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
