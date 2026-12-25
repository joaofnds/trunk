//! The lane HEAD's branch keeps, and what may continue it upwards.
//!
//! Every repository below uses one file, so checking `main` out at the end leaves a clean
//! worktree, and spaces commit timestamps a second apart: same-second commits sort
//! arbitrarily under `TOPOLOGICAL | TIME` and can render a coincidentally-correct layout.

use super::rows::{columns, has_fork_right, laid_out, row};
use super::shapes::continuations::{behind_upstream, behind_upstream_repo, two_base_commits};
use super::shapes::{History, MAIN, Shape, TOPIC, UPSTREAM};
use crate::graph_layout::EdgeType;

/// The mid-rebase shape: HEAD detached at a1 (parent r2), reachable from no ref.
///
/// Remote chain base -> r1 -> r2 (`refs/remotes/origin/main` + tag), local main
/// base -> m1 -> m2 -> m3 with newer timestamps so it sorts on top.
///
/// Stays repository-built rather than moving to a capture: the "Two kinds of
/// test" rule lists this test under set (b), and migrating it reaches
/// `just graph-capture`.
fn build_detached_rebase_repo() -> Shape {
    let history = History::new();
    let upstream = history.on(UPSTREAM);
    let base = upstream.commit(1000, "base", ("b.txt", "b"), &[]);
    let r1 = upstream.commit(2000, "r1", ("r1.txt", "r1"), &[base]);
    let r2 = upstream.commit(3000, "r2", ("r2.txt", "r2"), &[r1]);
    let tagged = history.repo.find_object(r2, None).unwrap();
    history.repo.tag_lightweight("v1", &tagged, false).unwrap();
    drop(tagged);

    let main = history.on(MAIN);
    let m1 = main.commit(4000, "m1", ("m1.txt", "m1"), &[base]);
    let m2 = main.commit(5000, "m2", ("m2.txt", "m2"), &[m1]);
    main.commit(6000, "m3", ("m3.txt", "m3"), &[m2]);

    history.repo.set_head_detached(r2).unwrap();
    history
        .on("HEAD")
        .commit(7000, "a1", ("a1.txt", "a1"), &[r2]);

    history.finish()
}

#[test]
fn detached_head_marks_first_parent_chain() {
    let (_directory, mut repo) = build_detached_rebase_repo();

    let result = laid_out(&mut repo);
    let commits = &result.commits;

    assert!(
        commits.iter().all(|c| !c.is_head),
        "detached HEAD: no row should be is_head"
    );
    assert!(
        !commits.iter().any(|c| c.summary == "a1"),
        "detached-only commit a1 should have no row"
    );

    let head_chain: Vec<&str> = commits
        .iter()
        .filter(|c| c.in_head_chain)
        .map(|c| c.summary.as_str())
        .collect();
    assert_eq!(head_chain, ["r2", "r1", "base"]);
}

#[test]
fn upstream_chain_shares_the_head_lane() {
    let (_directory, mut repo) = behind_upstream_repo();

    let commits = laid_out(&mut repo).commits;

    assert_eq!(
        columns(&commits, ["up5", "up4", "up3", "base2", "base1"]),
        [0; 5]
    );
}

#[test]
fn upstream_chain_keeps_the_head_color() {
    let (_directory, mut repo) = behind_upstream_repo();

    let commits = laid_out(&mut repo).commits;

    let head_color = row(&commits, "base2").color_index;
    assert_eq!(
        ["up5", "up4", "up3"].map(|summary| row(&commits, summary).color_index),
        [head_color; 3]
    );
}

#[test]
fn head_tip_emits_no_fork_into_its_upstream() {
    let (_directory, mut repo) = behind_upstream_repo();

    let commits = laid_out(&mut repo).commits;

    assert!(
        !has_fork_right(row(&commits, "base2")),
        "the DAG is linear here, so no fork belongs at the head tip: {:?}",
        row(&commits, "base2").edges
    );
    let without_a_straight_edge: Vec<&str> = ["up5", "up4", "up3"]
        .into_iter()
        .filter(|summary| {
            !row(&commits, summary).edges.iter().any(|e| {
                e.from_column == 0 && e.to_column == 0 && matches!(e.edge_type, EdgeType::Straight)
            })
        })
        .collect();
    assert_eq!(without_a_straight_edge, Vec::<&str>::new());
}

#[test]
fn local_descendant_shares_the_lane_in_its_own_color() {
    let history = History::new();
    let base2 = two_base_commits(&history);
    let descendant = history.on("refs/heads/new");
    let new1 = descendant.commit(3000, "new1", ("f.txt", "3"), &[base2]);
    descendant.commit(4000, "new2", ("f.txt", "4"), &[new1]);
    history.checkout_main();
    let (_directory, mut repo) = history.finish();

    let commits = laid_out(&mut repo).commits;

    assert_eq!(
        columns(&commits, ["new2", "new1", "base2", "base1"]),
        [0; 4]
    );
    assert_ne!(
        row(&commits, "new1").color_index,
        row(&commits, "base2").color_index,
        "`new` is not main's tracked upstream, so it takes its own color"
    );
    assert!(!has_fork_right(row(&commits, "base2")));
}

#[test]
fn upstream_outranks_a_topic_branch_for_the_head_lane() {
    let history = History::new();
    let base2 = behind_upstream(&history);
    let topic = history.on(TOPIC);
    let topic1 = topic.commit(6000, "topic1", ("f.txt", "6"), &[base2]);
    topic.commit(7000, "topic2", ("f.txt", "7"), &[topic1]);
    history.checkout_main();
    let (_directory, mut repo) = history.finish();

    let commits = laid_out(&mut repo).commits;

    assert_eq!(
        columns(&commits, ["up5", "up4", "up3"]),
        [0; 3],
        "the tracked upstream outranks a newer topic branch"
    );
    assert!(
        !columns(&commits, ["topic2", "topic1"]).contains(&0),
        "the topic branches right"
    );
    assert!(
        has_fork_right(row(&commits, "base2")),
        "topic forks off the head tip"
    );
}

#[test]
fn diverged_branch_keeps_the_head_lane_and_still_forks() {
    let history = History::new();
    history.track_origin_main();
    let base2 = two_base_commits(&history);
    let upstream = history.on(UPSTREAM);
    let up3 = upstream.commit(3000, "up3", ("f.txt", "3"), &[base2]);
    upstream.commit(4000, "up4", ("f.txt", "4"), &[up3]);
    let main = history.on(MAIN);
    let local5 = main.commit(5000, "local5", ("f.txt", "5"), &[base2]);
    main.commit(6000, "local6", ("f.txt", "6"), &[local5]);
    history.checkout_main();
    let (_directory, mut repo) = history.finish();

    let commits = laid_out(&mut repo).commits;

    assert_eq!(
        columns(&commits, ["local6", "local5"]),
        [0; 2],
        "HEAD keeps the leftmost lane"
    );
    assert_ne!(row(&commits, "up4").column, 0, "a diverged upstream forks");
    assert!(
        has_fork_right(row(&commits, "base2")),
        "the DAG really forks here"
    );
}
