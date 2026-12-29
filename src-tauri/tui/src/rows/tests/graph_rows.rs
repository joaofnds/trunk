use trunk_git::commit_id::CommitId;
use trunk_git::graph_layout::{EdgeType, GraphCommit, GraphEdge};
use trunk_git::test_rows::blank_row;

use crate::rails::Link;

pub(super) fn commit(letter: char, column: usize, color: usize, parents: &[char]) -> GraphCommit {
    GraphCommit {
        parent_oids: parents.iter().copied().map(id).collect(),
        column,
        color_index: color,
        is_merge: parents.len() > 1,
        ..blank_row(id(letter))
    }
}

fn id(letter: char) -> CommitId {
    format!("{:040x}", u32::from(letter)).parse().unwrap()
}

pub(super) fn straight(column: usize, color: usize) -> GraphEdge {
    GraphEdge {
        from_column: column,
        to_column: column,
        edge_type: EdgeType::Straight,
        color_index: color,
        dashed: false,
    }
}

pub(super) fn link(parent_row: usize, color: usize) -> Link {
    Link {
        parent_row,
        color,
        dashed: false,
    }
}
