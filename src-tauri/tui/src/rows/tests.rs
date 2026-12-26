mod graph_rows;
mod link_cases;

use trunk_git::graph_layout::GraphCommit;

use super::nodes;
use crate::gui_cases::assert_each;
use crate::rails::{Link, Marker, Node};
use graph_rows::{commit, link};
use link_cases::{CaseCommit, LinkCase, links};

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
    let commits = [commit('b', 0, 0, &['a', 'x']), commit('a', 0, 0, &[])];

    let nodes = nodes(&commits, false);

    assert_eq!(nodes[0].links, [link(1, 0)]);
}

#[test]
fn a_stash_is_marked_and_its_link_dashed() {
    let stash = GraphCommit {
        is_stash: true,
        ..commit('s', 1, 3, &['a'])
    };
    let commits = [stash, commit('a', 0, 0, &[])];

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
        ..commit('h', 1, 5, &[])
    };
    let commits = [commit('t', 0, 0, &['h']), head];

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
