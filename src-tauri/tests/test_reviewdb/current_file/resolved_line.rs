use std::os::unix::fs::PermissionsExt as _;

use trunk_review::content_pin::Selection;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb;
use trunk_review::reviewdb::stale;
use trunk_review::submission::{CurrentFileComment, submit_on_current_file};

use crate::common::context::TestContext;
use crate::fixtures::stored::only_thread;

/// The insert and the stale pass write the same column, so the pass must leave a
/// freshly submitted line alone and still be free to clear it when the block goes.
#[test]
fn a_recompute_over_an_unchanged_file_leaves_the_submitted_line_alone() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "alpha\nbravo\ncharlie\n")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_on_current_file(
        &store,
        &canonical,
        CurrentFileComment {
            file_path: "a.txt".to_string(),
            selection: Selection::Lines { start: 2, end: 2 },
            text: "look at this".to_string(),
            delivery: Delivery::Send,
        },
        1_000,
    )
    .unwrap();

    let changed = stale::recompute(&store, &canonical).unwrap();

    assert_eq!(changed, 0, "nothing moved, so nothing is written");
    assert_eq!(only_thread(&store, &canonical).resolved_start_line, Some(2));
}

/// Losing the block clears the line as well as setting the marker: they are one
/// condition, and the frontend renders inline on the line alone.
#[test]
fn losing_the_pinned_block_clears_the_resolved_line() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "alpha\nbravo\ncharlie\n")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_on_current_file(
        &store,
        &canonical,
        CurrentFileComment {
            file_path: "a.txt".to_string(),
            selection: Selection::Lines { start: 2, end: 2 },
            text: "look at this".to_string(),
            delivery: Delivery::Send,
        },
        1_000,
    )
    .unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "alpha\ncharlie\n").unwrap();
    stale::recompute(&store, &canonical).unwrap();

    let gone = only_thread(&store, &canonical);
    assert_eq!((gone.resolved_start_line, gone.stale), (None, true));
}

/// Restoring the block restores the line, not just the marker: the frontend
/// renders inline on the line alone, so a thread whose marker cleared while its
/// line stayed NULL would read fresh in the panel and appear nowhere in the file.
#[test]
fn restoring_the_pinned_block_restores_the_resolved_line() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "alpha\nbravo\ncharlie\n")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_on_current_file(
        &store,
        &canonical,
        CurrentFileComment {
            file_path: "a.txt".to_string(),
            selection: Selection::Lines { start: 2, end: 2 },
            text: "look at this".to_string(),
            delivery: Delivery::Send,
        },
        1_000,
    )
    .unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "alpha\ncharlie\n").unwrap();
    stale::recompute(&store, &canonical).unwrap();
    assert_eq!(only_thread(&store, &canonical).resolved_start_line, None);

    std::fs::write(ctx.repo_path().join("a.txt"), "alpha\nbravo\ncharlie\n").unwrap();
    stale::recompute(&store, &canonical).unwrap();

    let back = only_thread(&store, &canonical);
    assert_eq!(
        (back.resolved_start_line, back.stale),
        (Some(2), false),
        "restoring the block restores the line the frontend renders at",
    );
}

/// The marker is stored, so one refused read would otherwise tell every later reader
/// that code nobody touched is gone.
#[test]
fn a_pinned_file_that_will_not_read_keeps_its_threads_marker_and_line() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "alpha\nbravo\ncharlie\n")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_on_current_file(
        &store,
        &canonical,
        CurrentFileComment {
            file_path: "a.txt".to_string(),
            selection: Selection::Lines { start: 2, end: 2 },
            text: "look at this".to_string(),
            delivery: Delivery::Send,
        },
        1_000,
    )
    .unwrap();

    std::fs::set_permissions(
        ctx.repo_path().join("a.txt"),
        std::fs::Permissions::from_mode(0o000),
    )
    .unwrap();
    let changed = stale::recompute(&store, &canonical).unwrap();

    let kept = only_thread(&store, &canonical);
    assert_eq!(changed, 0);
    assert_eq!((kept.resolved_start_line, kept.stale), (Some(2), false));
}
