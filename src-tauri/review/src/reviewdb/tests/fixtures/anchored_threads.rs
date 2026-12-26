use crate::anchor::{Anchor, FileLines, Side, Source};
use crate::delivery::Delivery;
use crate::reviewdb::threads::NewThread;
use crate::snapshot::SnapshotKind;
use crate::submission::submit;
use crate::target::{Scope, Target};
use crate::{reviewdb, snapshot_pins};
use trunk_git::commit_id::CommitId;

use crate::reviewdb::tests::fixtures::comments::{on_lines, submission};
use crate::test_context::TestContext;

/// A sweep clock past every test's mint time plus the in-flight grace window,
/// so a test that wants the grace window's protection asks for it explicitly.
pub(crate) const SWEEP_NOW: i64 = 10_000 + crate::reviewdb::pins::IN_FLIGHT_GRACE_SECS;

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
        lines: the_one_line_of_a_txt(),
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
    let repo = ctx.repo();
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
        lines: the_one_line_of_a_txt(),
    });
    submit(&store, &canonical, request, 1_000).unwrap();

    (ctx, store)
}

pub(crate) fn a_diff_thread_on(commit_oid: CommitId) -> NewThread {
    let mut request = submission("about the fetched commit");
    request.target = on_lines(Anchor {
        commit_oid,
        lines: the_one_line_of_a_txt(),
    });

    request
}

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
                pin: crate::content_pin::ContentPin {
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

fn the_one_line_of_a_txt() -> FileLines {
    FileLines {
        file_path: "a.txt".to_string(),
        source: Source::Diff,
        side: Side::New,
        start_line: 1,
        end_line: 1,
    }
}
