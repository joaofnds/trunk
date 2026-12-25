use git2::Oid;
use trunk_git::commit_id::CommitId;
use trunk_git::types::{GraphCommit, GraphResult, RefLabel, RefType};

use super::{CommitSet, SessionCommit};
use crate::test_history::{TestHistory, missing_commit};

fn ids(oids: &[Oid]) -> Vec<CommitId> {
    oids.iter().copied().map(CommitId::from).collect()
}

fn drawn(oid: Oid) -> GraphCommit {
    GraphCommit {
        oid: oid.to_string(),
        short_oid: String::new(),
        summary: String::new(),
        body: None,
        author_name: String::new(),
        author_email: String::new(),
        author_timestamp: 0,
        parent_oids: Vec::new(),
        column: 0,
        color_index: 0,
        edges: Vec::new(),
        refs: Vec::new(),
        is_head: false,
        is_merge: false,
        is_branch_tip: false,
        is_stash: false,
        in_head_chain: false,
        lane_ref: None,
    }
}

fn graph(commits: Vec<GraphCommit>) -> GraphResult {
    GraphResult {
        commits,
        max_columns: 1,
    }
}

fn listed(set: &CommitSet, history: &TestHistory, graph: &GraphResult) -> Vec<SessionCommit> {
    set.in_graph_order(graph, &history.repo).unwrap()
}

fn oids(listed: &[SessionCommit]) -> Vec<CommitId> {
    listed.iter().map(|commit| commit.oid).collect()
}

#[test]
fn lists_commits_in_the_order_the_graph_draws_them() {
    let history = TestHistory::new();
    let set = CommitSet {
        picked: ids(&[history.fork, history.main]),
        ..CommitSet::default()
    };
    let graph = graph(vec![
        drawn(history.main),
        drawn(history.middle),
        drawn(history.fork),
    ]);

    let listed = listed(&set, &history, &graph);

    assert_eq!(oids(&listed), ids(&[history.main, history.fork]));
}

#[test]
fn lists_a_commit_once_when_it_is_both_picked_and_discussed() {
    let history = TestHistory::new();
    let set = CommitSet {
        picked: ids(&[history.main]),
        threaded: ids(&[history.main]),
        ..CommitSet::default()
    };

    let listed = listed(&set, &history, &graph(Vec::new()));

    assert_eq!(oids(&listed), ids(&[history.main]));
}

#[test]
fn tells_picked_commits_from_ones_only_a_thread_is_about() {
    let history = TestHistory::new();
    let set = CommitSet {
        picked: ids(&[history.fork]),
        threaded: ids(&[history.main]),
        ..CommitSet::default()
    };

    let listed = listed(&set, &history, &graph(vec![drawn(history.main)]));

    let picked: Vec<_> = listed.iter().map(|commit| commit.picked).collect();
    assert_eq!(picked, [false, true]);
}

#[test]
fn marks_the_commits_that_hold_uncommitted_work() {
    let history = TestHistory::new();
    let set = CommitSet {
        threaded: ids(&[history.main, history.fork]),
        snapshots: ids(&[history.fork]),
        ..CommitSet::default()
    };

    let listed = listed(&set, &history, &graph(vec![drawn(history.main)]));

    let snapshots: Vec<_> = listed.iter().map(|commit| commit.is_snapshot).collect();
    assert_eq!(snapshots, [false, true]);
}

#[test]
fn gives_a_drawn_commit_the_lane_the_graph_drew_it_on() {
    let history = TestHistory::new();
    let set = CommitSet {
        picked: ids(&[history.main]),
        ..CommitSet::default()
    };
    let graph = graph(vec![GraphCommit {
        color_index: 3,
        lane_ref: Some(RefLabel {
            name: "refs/heads/main".to_owned(),
            short_name: "main".to_owned(),
            ref_type: RefType::LocalBranch,
            is_head: true,
            color_index: 3,
        }),
        ..drawn(history.main)
    }]);

    let listed = listed(&set, &history, &graph);

    let lane = listed[0].lane_ref.as_ref().map(|lane| lane.name.as_str());
    assert_eq!(
        (lane, listed[0].color_index),
        (Some("refs/heads/main"), Some(3))
    );
}

mod when_the_graph_did_not_draw_a_commit {
    use super::*;

    #[test]
    fn lists_it_after_the_ones_it_drew() {
        let history = TestHistory::new();
        let set = CommitSet {
            picked: ids(&[history.root, history.main]),
            ..CommitSet::default()
        };

        let listed = listed(&set, &history, &graph(vec![drawn(history.main)]));

        assert_eq!(oids(&listed), ids(&[history.main, history.root]));
    }

    #[test]
    fn reads_it_from_the_repository() {
        let history = TestHistory::new();
        let set = CommitSet {
            picked: ids(&[history.root]),
            ..CommitSet::default()
        };

        let listed = listed(&set, &history, &graph(Vec::new()));

        let root = &listed[0];
        assert_eq!(
            (root.summary.as_str(), root.author_timestamp, root.exists),
            ("root", Some(100), true)
        );
    }

    #[test]
    fn gives_it_no_lane() {
        let history = TestHistory::new();
        let set = CommitSet {
            picked: ids(&[history.root]),
            ..CommitSet::default()
        };

        let listed = listed(&set, &history, &graph(Vec::new()));

        assert!(listed[0].lane_ref.is_none() && listed[0].color_index.is_none());
    }

    #[test]
    fn says_so_when_the_repository_lost_it_too() {
        let history = TestHistory::new();
        let set = CommitSet {
            picked: ids(&[missing_commit()]),
            ..CommitSet::default()
        };

        let listed = listed(&set, &history, &graph(Vec::new()));

        let gone = &listed[0];
        assert_eq!(
            (gone.summary.as_str(), gone.author_timestamp, gone.exists),
            ("(unavailable)", None, false)
        );
    }
}
