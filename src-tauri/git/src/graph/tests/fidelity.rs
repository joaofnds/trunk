//! Rebuild every repository a named-rule test was captured from, capture it through
//! the production path, and compare against the committed input.
//!
//! A named-rule test reads `graph-corpus/rule-inputs/<shape>.json` and never calls `capture()`, so
//! without this check the claim "the committed data is what the repository produces" would be
//! true only on the day it was captured. Ignored by default: rebuilding the repositories is
//! the cost the migration removes from the fast loop. `just graph-fidelity` runs it.

use std::path::Path;

use git2::Repository;

use super::super::capture;
use super::rule_inputs;
use super::shapes::backdated_stashes::{
    backdated_stash_repo, orphan_stash_repo, stash_on_stash_repo, tagged_stash_repo,
    two_backdated_stashes_repo,
};
use super::shapes::continuations::{
    behind_upstream_dirty_repo, behind_upstream_repo, non_upstream_continuation_dirty_repo,
    non_upstream_continuation_repo, stash_on_upstream_extension_tip_repo,
    stash_under_extended_head_lane_repo,
};
use super::shapes::merges::{
    branch_fork_repo, criss_cross_merge_repo, freed_column_reuse_repo, merge_feature_repo,
    merge_two_parents_repo, octopus_three_branches_repo, octopus_two_branches_repo,
};
use super::shapes::stashes::{
    stash_on_head_tip_repo, stash_on_mid_chain_repo, stash_on_tip_dirty_tracked_repo,
    stash_on_tip_staged_repo, stash_on_tip_untracked_repo, stash_on_tip_with_ignore_repo,
    stash_with_topic_branch_repo, topic_below_clean_repo, topic_below_dirty_repo,
    two_stashes_one_parent_repo,
};
use super::shapes::{Shape, opened};
use crate::graph_input::{CapturedGraph, FixtureInput};
use crate::status::working_tree;
use crate::test_repo::RepositoryBuilder;

/// Set by `just graph-capture`, never by an ordinary test recipe. An input that rewrites
/// itself as a side effect of running the suite pins nothing.
const UPDATE_VAR: &str = "TRUNK_CAPTURE_GRAPH_INPUTS";

const DRIFT_HINT: &str = "A captured input that no longer matches a fresh capture is a \
suspected defect, not a stale artifact. The tests reading it are pinned against data the \
repository no longer produces. Investigate first; re-capture with `just graph-capture` only \
once you know why it moved, and only at the user's explicit direction.";

/// A captured input's name, and the repository it is captured from.
type NamedShape = (&'static str, fn() -> Shape);

/// Every repository shape a migrated placement test reads.
const SHAPES: &[NamedShape] = &[
    ("linear-topology", linear_topology_repo),
    ("linear-300-commits", linear_300_commits_repo),
    ("backdated-stash", backdated_stash_repo),
    ("branch-fork", branch_fork_repo),
    ("criss-cross-merge", criss_cross_merge_repo),
    ("freed-column-reuse", freed_column_reuse_repo),
    ("merge-feature", merge_feature_repo),
    ("orphan-stash", orphan_stash_repo),
    ("stash-on-head-tip", stash_on_head_tip_repo),
    ("stash-tip-clean", stash_on_tip_with_ignore_repo),
    ("stash-tip-dirty-tracked", stash_on_tip_dirty_tracked_repo),
    ("stash-tip-staged", stash_on_tip_staged_repo),
    ("stash-tip-untracked", stash_on_tip_untracked_repo),
    ("topic-below-clean", topic_below_clean_repo),
    ("topic-below-dirty", topic_below_dirty_repo),
    ("stash-on-mid-chain", stash_on_mid_chain_repo),
    (
        "stash-under-extended-head-lane",
        stash_under_extended_head_lane_repo,
    ),
    ("stash-with-topic-branch", stash_with_topic_branch_repo),
    ("two-stashes-one-parent", two_stashes_one_parent_repo),
    ("stash-on-stash", stash_on_stash_repo),
    ("tagged-stash", tagged_stash_repo),
    ("two-backdated-stashes", two_backdated_stashes_repo),
    ("merge-two-parents", merge_two_parents_repo),
    ("octopus-three-branches", octopus_three_branches_repo),
    ("octopus-two-branches", octopus_two_branches_repo),
    ("non-upstream-continuation", non_upstream_continuation_repo),
    (
        "non-upstream-continuation-dirty",
        non_upstream_continuation_dirty_repo,
    ),
    ("behind-upstream", behind_upstream_repo),
    ("behind-upstream-dirty", behind_upstream_dirty_repo),
    (
        "stash-on-upstream-extension-tip",
        stash_on_upstream_extension_tip_repo,
    ),
];

fn linear_topology_repo() -> Shape {
    let directory = RepositoryBuilder::new()
        .with_file("f0.txt", "f0")
        .with_commit("C0")
        .with_file("f1.txt", "f1")
        .with_commit("C1")
        .with_file("f2.txt", "f2")
        .with_commit("C2")
        .build();

    opened(directory)
}

fn linear_300_commits_repo() -> Shape {
    let mut builder = RepositoryBuilder::new();
    for i in 0..300 {
        builder.with_file(&format!("file{i}.txt"), &format!("content {i}"));
        builder.with_commit(&format!("Commit {i}"));
    }

    opened(builder.build())
}

#[expect(
    clippy::disallowed_methods,
    reason = "scripts/graph-capture.sh asks for new inputs through it"
)]
fn update_requested() -> bool {
    std::env::var_os(UPDATE_VAR).is_some()
}

/// Everything `graph::snapshot` reads from `repo`, rendered as the committed file. The wip count
/// is the one `RepoView.svelte` passes alongside the layout.
fn render(repo: &mut Repository) -> String {
    let tree = working_tree(repo).expect("read the changed files");

    let input = FixtureInput {
        wip_count: tree.staged.len() + tree.unstaged.len() + tree.conflicted.len(),
        capture: CapturedGraph::from_source(&capture(repo).expect("capture repository")),
    };

    let mut json = serde_json::to_string_pretty(&input).expect("serialize fixture input");
    json.push('\n');
    json
}

fn write(path: &Path, contents: &str) {
    std::fs::create_dir_all(path.parent().expect("input has a parent")).expect("create inputs dir");
    std::fs::write(path, contents).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
}

fn input_drift() -> Vec<String> {
    let mut drifted = Vec::new();

    for (name, build) in SHAPES {
        let (_directory, mut repo) = build();
        let rendered = render(&mut repo);
        let committed = rule_inputs::path(name);

        if update_requested() {
            write(&committed, &rendered);
            continue;
        }
        match std::fs::read_to_string(&committed) {
            Ok(found) if found == rendered => {}
            Ok(_) => drifted.push(format!("{name}: changed")),
            Err(_) => drifted.push(format!("{name}: nothing captured")),
        }
    }

    drifted
}

#[test]
#[ignore = "rebuilds every fixture repository; `just graph-fidelity` runs it"]
fn every_committed_input_matches_a_fresh_capture() {
    let drifted = input_drift();

    assert!(
        drifted.is_empty(),
        "{} captured input(s) no longer match a fresh capture:\n  {}\n\n{DRIFT_HINT}",
        drifted.len(),
        drifted.join("\n  "),
    );
}
