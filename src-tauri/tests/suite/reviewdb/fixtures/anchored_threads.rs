use trunk_git::commit_id::CommitId;
use trunk_review::anchor::{Anchor, FileLines, Side, Source};
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::threads::NewThread;
use trunk_review::snapshot::SnapshotKind;
use trunk_review::submission::submit;
use trunk_review::target::{Scope, Target};
use trunk_review::{reviewdb, snapshot_pins};

use crate::common::context::TestContext;
use crate::reviewdb::fixtures::comments::{on_lines, submission};

/// A sweep clock past every test's mint time plus the in-flight grace window,
/// so a test that wants the grace window's protection asks for it explicitly.
pub(crate) const SWEEP_NOW: i64 = 10_000 + trunk_review::reviewdb::pins::IN_FLIGHT_GRACE_SECS;

/// A repo with an edited `a.txt`, a workdir snapshot of that edit, and a thread
/// anchored to the snapshot. Returns the context, the store and the snapshot
/// oid, which is what the staleness tests then move the repo away from.
pub(crate) fn a_thread_on_a_workdir_snapshot(
    text: &str,
) -> (TestContext, reviewdb::Store, CommitId) {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let snapshot = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();

    let mut request = submission(text);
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

    (ctx, store, snapshot)
}

pub(crate) fn a_thread_on_an_index_snapshot(text: &str) -> (TestContext, reviewdb::Store) {
    let ctx = TestContext::builder()
        .with_file("a.txt", "committed")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("a.txt"), "staged").unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(std::path::Path::new("a.txt")).unwrap();
    index.write().unwrap();
    drop(index);
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let snapshot = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Index, 1_000).unwrap();
    let mut request = submission(text);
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

    (ctx, store)
}

/// A request for a one-line diff thread on `a.txt` as `commit_oid` holds it.
pub(crate) fn a_diff_thread_on(commit_oid: CommitId) -> NewThread {
    let mut request = submission("about the fetched commit");
    request.target = on_lines(Anchor {
        commit_oid,
        lines: FileLines {
            file_path: "a.txt".to_string(),
            source: Source::Diff,
            side: Side::New,
            start_line: 1,
            end_line: 1,
        },
    });

    request
}

/// A repo holding `file` at `path`, with a current-file thread pinned to
/// `block` at occurrence `ordinal`. Returns the context and the store.
pub(crate) fn a_repo_with_a_pinned_block(
    path: &str,
    contents: &str,
    block: &str,
    ordinal: u32,
) -> (TestContext, reviewdb::Store) {
    let ctx = TestContext::builder()
        .with_file(path, contents)
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    submit(
        &store,
        &canonical,
        NewThread {
            text: "look at this".into(),
            target: Target::CurrentFile {
                pin: trunk_review::content_pin::ContentPin {
                    file_path: path.into(),
                    block: block.into(),
                    ordinal,
                    start_line: 1,
                    end_line: 1,
                },
                scope: Scope::Lines,
            },
            cached_excerpt: Some(block.into()),
            delivery: Delivery::Send,
        },
        1_000,
    )
    .unwrap();

    (ctx, store)
}
