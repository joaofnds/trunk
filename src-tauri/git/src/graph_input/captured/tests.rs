use super::*;
use crate::graph_input::drawn_rows::every_row;
use crate::graph_input::hand_walk::{commit_ids, source_using_every_captured_field};

#[test]
fn the_committed_form_round_trips_a_source() {
    let source = source_using_every_captured_field();

    let restored = CapturedGraph::from_source(&source).to_source();

    let rendered =
        |source: &GraphSource| serde_json::to_string(&every_row(source)).expect("serialize layout");
    assert_eq!(rendered(&restored), rendered(&source));
}

#[test]
fn the_committed_form_keeps_the_stash_order_it_was_given() {
    let source = source_using_every_captured_field();

    let captured = CapturedGraph::from_source(&source);

    let [newer_stash, older_stash] = commit_ids();
    assert_eq!(
        captured.stashes,
        [newer_stash.to_string(), older_stash.to_string()]
    );
}

#[test]
#[should_panic(expected = "graph_input: malformed oid")]
fn a_truncated_oid_in_a_committed_input_is_fatal() {
    let captured = CapturedGraph {
        oids: vec!["abc".to_owned()],
        parents: BTreeMap::new(),
        stashes: Vec::new(),
        head_tip: None,
        tracked_upstream: None,
        worktree_dirty: false,
        commits: BTreeMap::new(),
        refs: BTreeMap::new(),
    };

    captured.to_source();
}
