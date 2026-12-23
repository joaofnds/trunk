use serde::Deserialize;
use trunk_git::types::{EdgeType, GraphCommit, GraphEdge};

use super::nodes;
use crate::gui_cases::assert_each;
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

/// A repository's rows and the links between them, as `link-cases.json` states them for
/// both apps.
#[derive(Debug, Deserialize)]
struct LinkCase {
    dirty: bool,
    commits: Vec<CaseCommit>,
    links: Vec<CaseLink>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CaseCommit {
    oid: String,
    column: usize,
    color: usize,
    /// The colour of the lane that leaves the commit, when it is not its own.
    lane_color: Option<usize>,
    #[serde(default)]
    parents: Vec<String>,
    #[serde(default)]
    is_stash: bool,
    #[serde(default)]
    in_head_chain: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct CaseLink {
    from: usize,
    to: usize,
    color: usize,
    dashed: bool,
}

impl CaseCommit {
    fn commit(&self) -> GraphCommit {
        let parents: Vec<&str> = self.parents.iter().map(String::as_str).collect();

        GraphCommit {
            edges: self
                .lane_color
                .map(|color| straight(self.column, color))
                .into_iter()
                .collect(),
            is_stash: self.is_stash,
            in_head_chain: self.in_head_chain,
            ..commit(&self.oid, self.column, self.color, &parents)
        }
    }
}

fn links(nodes: &[Node]) -> Vec<CaseLink> {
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

#[test]
fn rows_are_linked_as_in_the_gui() {
    let cases: Vec<LinkCase> =
        serde_json::from_str(include_str!("../../../../src/lib/graph/link-cases.json")).unwrap();

    assert_each(&cases, |case| {
        let commits: Vec<GraphCommit> = case.commits.iter().map(CaseCommit::commit).collect();
        (links(&nodes(&commits, case.dirty)), case.links.clone())
    });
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
