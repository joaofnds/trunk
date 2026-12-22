use trunk_git::types::{EdgeType, GraphCommit, GraphEdge};

use super::nodes;
use crate::rails::{Link, Marker, Node};

fn commit(oid: &str, column: usize, color: usize, parents: &[&str]) -> GraphCommit {
    GraphCommit {
        oid: oid.to_owned(),
        short_oid: oid.to_owned(),
        summary: String::new(),
        body: None,
        author_name: String::new(),
        author_email: String::new(),
        author_timestamp: 0,
        parent_oids: parents.iter().map(|&p| p.to_owned()).collect(),
        column,
        color_index: color,
        edges: Vec::new(),
        refs: Vec::new(),
        is_head: false,
        is_merge: parents.len() > 1,
        is_branch_tip: false,
        is_stash: false,
        in_head_chain: false,
        lane_ref: None,
    }
}

fn straight(column: usize, color: usize) -> GraphEdge {
    GraphEdge {
        from_column: column,
        to_column: column,
        edge_type: EdgeType::Straight,
        color_index: color,
        dashed: false,
    }
}

fn link(parent_row: usize, color: usize) -> Link {
    Link {
        parent_row,
        color,
        dashed: false,
    }
}

#[test]
fn a_same_lane_link_takes_the_colour_of_the_lane_leaving_the_commit() {
    let tip = GraphCommit {
        edges: vec![straight(0, 4)],
        ..commit("b", 0, 2, &["a"])
    };
    let commits = [tip, commit("a", 0, 4, &[])];

    let nodes = nodes(&commits, false);

    assert_eq!(nodes[0].links, [link(1, 4)]);
}

#[test]
fn a_merge_link_takes_the_parents_colour_and_a_fork_link_the_childs() {
    let commits = [
        commit("m", 0, 0, &["a", "f"]),
        commit("f", 1, 1, &["a"]),
        commit("a", 0, 0, &[]),
    ];

    let nodes = nodes(&commits, false);

    assert_eq!(nodes[0].links, [link(2, 0), link(1, 1)]);
    assert_eq!(nodes[1].links, [link(2, 1)]);
}

#[test]
fn a_parent_outside_the_loaded_history_gets_no_link() {
    let commits = [commit("b", 0, 0, &["a", "gone"]), commit("a", 0, 0, &[])];

    let nodes = nodes(&commits, false);

    assert_eq!(nodes[0].links, [link(1, 0)]);
}

#[test]
fn a_stash_is_marked_and_its_link_dashed() {
    let stash = GraphCommit {
        is_stash: true,
        ..commit("s", 1, 3, &["a"])
    };
    let commits = [stash, commit("a", 0, 0, &[])];

    let nodes = nodes(&commits, false);

    assert_eq!(
        nodes[0],
        Node {
            column: 1,
            color: 3,
            marker: Marker::Stash,
            links: vec![Link {
                parent_row: 1,
                color: 3,
                dashed: true,
            }],
        }
    );
}

#[test]
fn a_dirty_worktree_puts_a_wip_row_above_the_head_chain() {
    let head = GraphCommit {
        in_head_chain: true,
        ..commit("h", 1, 5, &[])
    };
    let commits = [commit("t", 0, 0, &["h"]), head];

    let nodes = nodes(&commits, true);

    assert_eq!(
        nodes[0],
        Node {
            column: 1,
            color: 5,
            marker: Marker::Wip,
            links: vec![Link {
                parent_row: 2,
                color: 5,
                dashed: true,
            }],
        }
    );
    assert_eq!(nodes[1].links, [link(2, 0)]);
}
