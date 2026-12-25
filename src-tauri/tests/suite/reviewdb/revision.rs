use trunk_review::anchor::{Anchor, FileLines, Side, Source};
use trunk_review::reviewdb::{drafts, stale};
use trunk_review::snapshot::SnapshotKind;
use trunk_review::submission::submit;
use trunk_review::{reviewdb, snapshot_pins};

use crate::common::context::TestContext;
use crate::reviewdb::fixtures::comments::{draft, on_lines, submission};

#[test]
fn every_write_bumps_the_revision_except_the_draft_autosave() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let before = store.read(reviewdb::revision).unwrap();

    submit(&store, &canonical, submission("bump"), 1_000).unwrap();
    let after_thread = store.read(reviewdb::revision).unwrap();
    assert!(
        after_thread > before,
        "a thread submit must move the revision ({before} -> {after_thread})",
    );

    drafts::autosave(&store, &canonical, &draft("typing…"), 1_001).unwrap();
    assert_eq!(
        store.read(reviewdb::revision).unwrap(),
        after_thread,
        "the draft autosave must not move the revision",
    );
}

#[test]
fn discarding_a_draft_leaves_the_revision_alone() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    drafts::autosave(&store, &canonical, &draft("typing…"), 1_000).unwrap();
    let before = store.read(reviewdb::revision).unwrap();

    drafts::discard(&store, &canonical).unwrap();

    assert_eq!(store.read(reviewdb::revision).unwrap(), before);
}

#[test]
fn a_staleness_pass_that_changes_nothing_leaves_the_revision_alone() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let snapshot = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();
    let mut request = submission("still true");
    request.target = on_lines(Anchor {
        commit_oid: snapshot,
        lines: FileLines {
            file_path: "a.txt".to_string(),
            source: Source::Diff,
            side: Side::New,
            start_line: 1,
            end_line: 1,
        },
    });
    submit(&store, &canonical, request, 1_000).unwrap();
    let before = store.read(reviewdb::revision).unwrap();

    stale::recompute(&store, &canonical).unwrap();

    assert_eq!(
        before,
        store.read(reviewdb::revision).unwrap(),
        "the watcher fires on .git writes too, so a pass that moved no thread must not \
         make every window refetch every thread",
    );
}
