use super::*;
use crate::graph_input::drawn_rows::{self, every_row};
use crate::graph_input::hand_walk::{
    Walk, commit_ids, hiding, source_using_every_captured_field, tip_with_local_and_remote_main,
};
use crate::layout_dump;
use crate::types::GraphResult;

/// The graph as it reads with `visibility` applied to `source`.
fn laid_out_under(visibility: &RefVisibility, source: &GraphSource) -> GraphResult {
    every_row(&apply_visibility(source, visibility))
}

/// `main` and `origin/topic`, one commit each off a shared root.
fn main_beside_a_remote_topic() -> GraphSource {
    let [topic, tip, root] = commit_ids();

    Walk::default()
        .row(topic, [root])
        .line([tip, root])
        .checked_out(tip, "main")
        .remote_branch(topic, "origin/topic")
        .source()
}

#[test]
fn a_hidden_ref_drops_its_pill_and_the_commits_only_it_reaches() {
    let [_topic, tip, root] = commit_ids();

    let result = laid_out_under(
        &hiding(["refs/remotes/origin/topic"]),
        &main_beside_a_remote_topic(),
    );

    assert_eq!(drawn_rows::commits(&result), [tip, root]);
    assert_eq!(drawn_rows::pills(&result.commits[0]), ["main"]);
}

#[test]
fn a_hidden_ref_leaves_every_other_row_in_its_column() {
    let source = main_beside_a_remote_topic();

    let result = laid_out_under(&hiding(["refs/remotes/origin/topic"]), &source);

    let columns = |graph: &GraphResult| -> Vec<usize> {
        graph.commits.iter().map(|row| row.column).collect()
    };
    assert_eq!(columns(&result), columns(&every_row(&source))[1..]);
}

#[test]
fn a_commit_a_visible_ref_still_reaches_keeps_its_row_and_names_itself_by_that_ref() {
    let [tip, root] = commit_ids();

    let result = laid_out_under(
        &hiding(["refs/heads/main"]),
        &tip_with_local_and_remote_main(),
    );

    assert_eq!(drawn_rows::commits(&result), [tip, root]);
    assert_eq!(drawn_rows::pills(&result.commits[0]), ["origin/main"]);
    assert_eq!(
        drawn_rows::lane_name(&result.commits[0]),
        Some("origin/main")
    );
}

/// Column 0, the WIP row and the head-lane extension all assume HEAD's tip is in the walk.
#[test]
fn heads_own_branch_survives_hiding_the_whole_local_section() {
    let [tip, root] = commit_ids();
    let source = Walk::default()
        .line([tip, root])
        .checked_out(tip, "main")
        .branch(tip, "other")
        .source();

    let result = laid_out_under(&hiding(["refs/heads/main", "refs/heads/other"]), &source);

    assert_eq!(drawn_rows::commits(&result), [tip, root]);
    assert_eq!(drawn_rows::pills(&result.commits[0]), ["main"]);
}

#[test]
fn hiding_a_remote_takes_only_its_own_branches() {
    let [origin_topic, fork_topic, root] = commit_ids();
    let source = Walk::default()
        .row(origin_topic, [root])
        .row(fork_topic, [root])
        .line([root])
        .head(root)
        .remote_branch(origin_topic, "origin/topic")
        .remote_branch(fork_topic, "origin-fork/topic")
        .source();

    let result = laid_out_under(&hiding(["refs/remotes/origin/topic"]), &source);

    assert_eq!(drawn_rows::commits(&result), [fork_topic, root]);
}

#[test]
fn hiding_a_ref_leaves_the_stashes_in_the_walk() {
    let [stash, topic, tip] = commit_ids();
    let source = Walk::default()
        .stash(stash, [tip])
        .row(topic, [tip])
        .line([tip])
        .head(tip)
        .branch(topic, "topic")
        .source();

    let result = laid_out_under(&hiding(["refs/heads/topic"]), &source);

    assert_eq!(drawn_rows::commits(&result), [stash, tip]);
}

#[test]
fn a_hidden_stash_leaves_the_walk() {
    let [stash, tip] = commit_ids();
    let source = Walk::default()
        .stash(stash, [tip])
        .line([tip])
        .head(tip)
        .source();
    let hidden = RefVisibility {
        hidden_stashes: [stash.to_string()].into(),
        ..RefVisibility::default()
    };

    let result = laid_out_under(&hidden, &source);

    assert_eq!(drawn_rows::commits(&result), [tip]);
}

#[test]
fn an_empty_visibility_changes_nothing() {
    let source = source_using_every_captured_field();

    let result = laid_out_under(&RefVisibility::default(), &source);

    assert_eq!(
        layout_dump::render(&result),
        layout_dump::render(&every_row(&source))
    );
}

/// `src/lib/refs/ref-visibility.ts` sends these names, and one it sends that the filter does
/// not read hides nothing.
#[test]
fn the_wire_form_matches_the_frontends_field_names() {
    let visibility = RefVisibility {
        hidden_refs: ["refs/heads/topic".to_owned()].into(),
        hidden_stashes: ["abc".to_owned()].into(),
    };

    let json = serde_json::to_value(&visibility).expect("serialize");

    assert_eq!(
        json,
        serde_json::json!({ "hiddenRefs": ["refs/heads/topic"], "hiddenStashes": ["abc"] })
    );
    let back: RefVisibility = serde_json::from_value(json).expect("round trip");
    assert_eq!(back, visibility);
}

#[test]
fn a_partial_wire_form_fills_in_the_visible_default() {
    let json = serde_json::json!({ "hiddenRefs": ["refs/heads/topic"] });

    let parsed: RefVisibility = serde_json::from_value(json).expect("parse");

    assert_eq!(parsed, hiding(["refs/heads/topic"]));
}
