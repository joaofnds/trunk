use trunk_git::error::Code;
use trunk_review::anchor::{Anchor, FileLines, Side, Source};
use trunk_review::reviewdb::stale;
use trunk_review::snapshot::SnapshotKind;
use trunk_review::submission::submit;
use trunk_review::{reviewdb, snapshot_pins};

use crate::common::context::TestContext;
use crate::common::snapshots;
use crate::reviewdb::fixtures::anchored_threads::{
    SWEEP_NOW, a_diff_thread_on, a_thread_on_a_workdir_snapshot,
};
use crate::reviewdb::fixtures::comments::{on_lines, submission};
use crate::reviewdb::fixtures::stored::only_thread;

#[test]
fn a_commit_diff_thread_survives_a_staleness_pass() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    let head = repo
        .head()
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .id()
        .to_string();
    let mut request = submission("about the commit");
    request.target = on_lines(Anchor {
        commit_oid: head,
        lines: FileLines {
            file_path: "a.txt".to_string(),
            source: Source::Diff,
            side: Side::New,
            start_line: 1,
            end_line: 1,
        },
    });
    submit(&store, &canonical, request, 1_000).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 2_000).unwrap();

    stale::recompute(&store, &canonical).unwrap();

    assert!(
        !only_thread(&store, &canonical).stale,
        "an oid this repo never pinned as a snapshot is a real commit, and a commit-diff \
         thread never goes stale however far the working tree moves",
    );
}

/// Git lets a commit claim any author, so the author a snapshot carries proves
/// nothing about who minted it. A comment on a fetched commit is a commit-diff
/// thread, and a commit-diff thread never goes stale.
#[test]
fn a_commit_claiming_the_snapshot_author_never_goes_stale() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let impostor = snapshots::a_commit_impersonating_a_snapshot(&ctx);
    submit(&store, &canonical, a_diff_thread_on(&impostor), 1_000).unwrap();

    stale::recompute(&store, &canonical).unwrap();

    assert!(
        !only_thread(&store, &canonical).stale,
        "a commit Trunk never minted is a real commit whatever author it claims",
    );
}

/// A ref can land in the keepalive namespace without Trunk minting anything: a
/// mirror clone or a `+refs/*:refs/*` fetch puts one there, and the sweep adopts
/// every ref it finds. Adopting a pin must not make its commit a snapshot.
#[test]
fn a_commit_under_a_keepalive_ref_trunk_never_minted_never_goes_stale() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    let impostor = snapshots::a_commit_impersonating_a_snapshot(&ctx);
    trunk_review::snapshot::keep_snapshot_ref(&repo, git2::Oid::from_str(&impostor).unwrap())
        .unwrap();
    snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();
    assert!(
        store
            .read(|c| reviewdb::pins::recorded(c, &canonical, &impostor))
            .unwrap(),
        "the sweep must adopt the planted ref, or this test exercises nothing",
    );
    submit(&store, &canonical, a_diff_thread_on(&impostor), SWEEP_NOW).unwrap();

    stale::recompute(&store, &canonical).unwrap();

    assert!(
        !only_thread(&store, &canonical).stale,
        "a ref someone else put in the keepalive namespace is not Trunk's mint record",
    );
}

/// The excerpt is the only surviving copy of the code once the anchor object is
/// collected, so the comment cannot be checked against anything. A reader told
/// the thread is fresh is told the dangerous falsehood.
#[test]
fn a_thread_whose_anchor_object_is_collected_is_stale() {
    let (ctx, store, snapshot) = a_thread_on_a_workdir_snapshot("this line is wrong");
    let canonical = ctx.repo_path().canonicalize().unwrap();

    snapshots::collect_the_object(&ctx, &snapshot);
    let changed = stale::recompute(&store, &canonical).unwrap();

    assert_eq!(changed, 1, "the collected thread must change value");
    assert!(
        only_thread(&store, &canonical).stale,
        "a thread whose anchor snapshot is unrecoverable is maximally stale",
    );
}

/// A commit that will not read is not a commit that is gone. A repack can fail
/// a read of a live commit for one pass, and a marker written from that failure
/// tells the reader the code is unrecoverable when it is one retry away.
#[test]
fn a_thread_whose_anchor_object_will_not_read_is_not_marked_stale() {
    let (ctx, store, snapshot) = a_thread_on_a_workdir_snapshot("this line is wrong");
    let canonical = ctx.repo_path().canonicalize().unwrap();
    snapshots::make_the_object_unreadable(&ctx, &snapshot);

    let outcome = stale::recompute(&store, &canonical);

    assert_eq!(
        outcome.map_err(|failure| failure.code),
        Err(Code::GitError),
        "the pass reports the read it could not make",
    );
    assert!(
        !only_thread(&store, &canonical).stale,
        "a failed read says nothing about whether the commit is gone",
    );
}
