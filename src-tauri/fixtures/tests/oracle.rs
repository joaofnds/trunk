mod common;

use common::loose_objects;
use common::oracles::assert_matches_oracle;

#[test]
fn stash_lanes_matches_its_oracle() {
    let out = assert_matches_oracle("06-stash-lanes");

    assert_eq!(
        loose_objects(&out.path().join("stash-lanes/18-many-files")),
        0,
        "18-many-files is built as one pack"
    );
}

#[test]
fn graph_lanes_matches_its_oracle() {
    assert_matches_oracle("04-graph-lanes");
}

#[test]
fn graph_merges_matches_its_oracle() {
    assert_matches_oracle("05-graph-merges");
}

#[test]
fn commit_message_matches_its_oracle() {
    assert_matches_oracle("01-commit-message");
}

#[test]
fn staging_ignore_ws_matches_its_oracle() {
    assert_matches_oracle("03-staging-ignore-ws");
}

#[test]
fn remote_branch_matches_its_oracle() {
    assert_matches_oracle("07-remote-branch");
}

#[test]
fn merge_conflict_matches_its_oracle() {
    assert_matches_oracle("08-merge-conflict");
}

#[test]
fn kitchen_sink_matches_its_oracle() {
    assert_matches_oracle("09-kitchen-sink");
}

#[test]
fn nested_conflict_matches_its_oracle() {
    assert_matches_oracle("10-nested-conflict");
}

#[test]
fn diff_scenarios_matches_its_oracle() {
    assert_matches_oracle("02-diff-scenarios");
}

#[test]
fn rendered_markdown_matches_its_oracle() {
    assert_matches_oracle("11-rendered-markdown");
}

#[test]
fn deep_history_matches_its_oracle() {
    let out = assert_matches_oracle("12-deep-history");

    assert_eq!(
        loose_objects(&out.path().join("deep-history")),
        0,
        "deep history is built as one pack"
    );
}

#[test]
fn snapshot_impostor_matches_its_oracle() {
    assert_matches_oracle("13-snapshot-impostor");
}

#[test]
fn merge_line_history_matches_its_oracle() {
    assert_matches_oracle("14-merge-line-history");
}
