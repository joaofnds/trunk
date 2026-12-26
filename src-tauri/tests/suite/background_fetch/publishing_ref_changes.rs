use serde_json::{Value, json};
use std::path::Path;
use tauri::Manager;
use trunk_git::repository::shared_directory;
use trunk_lib::remote_ops::{RemoteReservation, RemoteTarget};
use trunk_lib::repo_changed::RepoChanged;
use trunk_lib::state::{GraphRevision, RunningOp};
use trunk_lib::watcher::WatcherState;

use crate::background_fetch::fixtures::graph::has_ref;
use crate::background_fetch::fixtures::harness::Harness;
use crate::background_fetch::fixtures::remotes::RemoteFixture;

fn assert_changed_once(
    harness: &Harness,
    path: &Path,
    before: &trunk_git::graph_input::GraphSnapshot,
) {
    let after = harness.snapshot(path);
    assert!(
        !after.same_capture_as(before),
        "a changed remote must replace the cached capture"
    );
    let graph = harness.graph(path);
    let changes = harness.changes();
    assert_eq!(
        changes,
        vec![RepoChanged {
            graph_revision: graph["revision"].as_u64().map(GraphRevision::numbered),
            refs_only: true,
            ..RepoChanged::whole_repo(path.to_str().unwrap().into())
        }]
    );
    assert!(
        harness.reconcile(path).is_none(),
        "a later duplicate ref report must not rebuild the graph"
    );
    assert!(
        harness.snapshot(path).same_capture_as(&after),
        "cached consumption must preserve the published capture"
    );
}

#[test]
fn a_remote_update_publishes_one_cached_revision() {
    let fixture = RemoteFixture::new();
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());
    let before = harness.snapshot(fixture.clone.path());
    let oid = fixture.advance_main();

    let report = harness.fetch(fixture.clone.path());

    assert_eq!(report["outcome"], "changed");
    assert_eq!(report["remotes"][0]["outcome"], "changed");
    assert_eq!(report["graph_error"], Value::Null);
    assert_eq!(fixture.seen_main(), Some(oid));
    assert_changed_once(&harness, fixture.clone.path(), &before);
}

#[test]
fn a_remote_deletion_publishes_one_cached_revision() {
    let fixture = RemoteFixture::new();
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());
    let before = harness.snapshot(fixture.clone.path());
    fixture
        .remote()
        .find_reference("refs/heads/other")
        .unwrap()
        .delete()
        .unwrap();

    let report = harness.fetch(fixture.clone.path());

    assert_eq!(report["outcome"], "changed");
    assert_eq!(
        fixture
            .clone()
            .find_reference("refs/remotes/origin/other")
            .err()
            .unwrap()
            .code(),
        git2::ErrorCode::NotFound
    );
    assert_changed_once(&harness, fixture.clone.path(), &before);
}

#[test]
fn a_tag_only_update_publishes_one_cached_revision() {
    let fixture = RemoteFixture::new();
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());
    let before = harness.snapshot(fixture.clone.path());
    fixture
        .remote()
        .reference("refs/tags/release", fixture.root, false, "fixture")
        .unwrap();

    let report = harness.fetch(fixture.clone.path());

    assert_eq!(report["outcome"], "changed");
    assert_eq!(
        fixture
            .clone()
            .find_reference("refs/tags/release")
            .unwrap()
            .target(),
        Some(fixture.root)
    );
    assert_changed_once(&harness, fixture.clone.path(), &before);
}

#[test]
fn a_tag_that_moved_on_the_remote_stays_and_the_branches_are_fetched() {
    let fixture = RemoteFixture::new();
    let tag = "refs/tags/release";
    fixture
        .clone()
        .reference(tag, fixture.root, false, "fixture")
        .unwrap();
    fixture
        .remote()
        .reference(tag, fixture.existing, false, "fixture")
        .unwrap();
    let update = fixture.advance_main();
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());

    let report = harness.fetch(fixture.clone.path());

    assert_eq!(report["remotes"][0]["outcome"], "changed");
    assert_eq!(fixture.seen_main(), Some(update));
    assert_eq!(fixture.clone().refname_to_id(tag).unwrap(), fixture.root);
}

#[test]
fn a_ref_move_to_an_existing_object_publishes_one_cached_revision() {
    let fixture = RemoteFixture::new();
    fixture.clone().find_object(fixture.existing, None).unwrap();
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());
    let before = harness.snapshot(fixture.clone.path());
    fixture
        .remote()
        .reference("refs/heads/main", fixture.existing, true, "fixture")
        .unwrap();

    let report = harness.fetch(fixture.clone.path());

    assert_eq!(report["outcome"], "changed");
    assert_eq!(fixture.seen_main(), Some(fixture.existing));
    assert_changed_once(&harness, fixture.clone.path(), &before);
}

#[test]
fn graph_indexed_reads_reject_a_replaced_revision_before_any_notification() {
    let fixture = RemoteFixture::new();
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());
    let old_revision = harness.graph(fixture.clone.path())["revision"]
        .as_u64()
        .unwrap();
    fixture
        .clone()
        .reference(
            "refs/remotes/origin/main",
            fixture.existing,
            true,
            "external fetch",
        )
        .unwrap();
    let published = harness.reconcile(fixture.clone.path()).unwrap();

    let page = harness.invoke("get_commit_graph", json!({ "path": fixture.clone.path().to_str().unwrap(), "offset": 200, "revision": old_revision }));
    let stats = harness.invoke("get_commit_stats", json!({ "path": fixture.clone.path().to_str().unwrap(), "offset": 0, "count": 200, "revision": old_revision }));
    let current = harness
        .invoke(
            "get_graph_prefix",
            json!({ "path": fixture.clone.path().to_str().unwrap(), "loaded": 400 }),
        )
        .unwrap();

    assert!(
        harness.changes().is_empty(),
        "revision fencing must work before an event is emitted"
    );
    assert!(published.revision > GraphRevision::numbered(old_revision));
    assert_eq!(page.unwrap_err()["code"], "graph_changed");
    assert_eq!(stats.unwrap_err()["code"], "graph_changed");
    assert_eq!(current["revision"], json!(published.revision));
    assert_eq!(current["commits"].as_array().unwrap().len(), 2);
}

#[test]
fn an_unchanged_fetch_of_a_watched_repository_keeps_its_capture() {
    let fixture = RemoteFixture::new();
    trunk_watch::settled::file_events_settled();
    let mut harness = Harness::with_watcher(WatcherState::default());
    harness.open_watched(fixture.clone.path());
    // The watch reported the whole repository when it went live, so the first fetch
    // captures it again. Only a later fetch can show that it keeps the capture.
    harness.fetch(fixture.clone.path());
    let told_before = harness.changes().len();
    let before = harness.snapshot(fixture.clone.path());

    let report = harness.fetch(fixture.clone.path());

    std::fs::write(fixture.clone.path().join("marker"), "marker").unwrap();
    harness.wait_until_told_of("marker");
    assert_eq!(report["outcome"], "unchanged");
    assert!(report["remotes"][0]["last_success_ms"].is_u64());
    assert_eq!(
        harness.changes()[told_before..],
        [RepoChanged {
            paths: vec!["marker".to_owned()],
            ..RepoChanged::whole_repo(fixture.path())
        }],
        "only the marker written afterwards may be reported"
    );
    assert!(
        harness
            .snapshot(fixture.clone.path())
            .same_capture_as(&before)
    );
}

mod when_the_watcher_reports_refs_too {
    use super::*;

    fn write_a_branch(fixture: &RemoteFixture) {
        fixture
            .clone()
            .reference(
                "refs/heads/terminal",
                fixture.root,
                false,
                "terminal update",
            )
            .unwrap();
    }

    #[test]
    fn a_fetched_ref_is_published_once() {
        let fixture = RemoteFixture::new();
        let mut harness = Harness::setup();
        harness.open(fixture.clone.path());
        fixture.advance_main();

        let fetched = harness.fetch(fixture.clone.path());
        harness.deliver_change(fixture.clone.path(), ".git/refs/remotes/origin/main");

        assert_eq!(fetched["graph_rebuilds"], 1);
        assert_eq!(harness.changes().len(), 1);
    }

    #[test]
    fn a_branch_made_in_a_terminal_is_published_once() {
        let fixture = RemoteFixture::new();
        let mut harness = Harness::setup();
        harness.open(fixture.clone.path());
        write_a_branch(&fixture);

        harness.deliver_change(fixture.clone.path(), ".git/refs/heads/terminal");

        assert_eq!(harness.changes().len(), 1);
        assert!(has_ref(
            &harness.graph(fixture.clone.path()),
            "refs/heads/terminal"
        ));
    }

    #[test]
    fn a_fetch_that_changed_nothing_publishes_nothing() {
        let fixture = RemoteFixture::new();
        let mut harness = Harness::setup();
        harness.open(fixture.clone.path());
        harness.fetch(fixture.clone.path());
        let before = harness.changes();

        let unchanged = harness.fetch(fixture.clone.path());
        harness.deliver_change(fixture.clone.path(), ".git/refs/remotes/origin/main");

        assert_eq!(unchanged["outcome"], "unchanged");
        assert_eq!(unchanged["graph_rebuilds"], 0);
        assert_eq!(harness.changes(), before);
    }

    #[test]
    fn a_branch_is_published_while_the_user_runs_a_remote_operation() {
        let fixture = RemoteFixture::new();
        let mut harness = Harness::setup();
        harness.open(fixture.clone.path());
        let running = harness.app().state::<RunningOp>();
        let _held = hold_the_repository(&running, &fixture);
        let revision = harness.graph(fixture.clone.path())["revision"]
            .as_u64()
            .map(GraphRevision::numbered);
        write_a_branch(&fixture);

        harness.deliver_change(fixture.clone.path(), ".git/refs/heads/terminal");

        let changes = harness.changes();
        assert_eq!(changes.len(), 1);
        assert!(changes[0].refs_only);
        assert!(changes[0].graph_revision > revision);
        assert!(running.0.lock().unwrap().busy(&fixture.path()));
        assert!(has_ref(
            &harness.graph(fixture.clone.path()),
            "refs/heads/terminal"
        ));
    }

    fn hold_the_repository<'op>(
        running: &'op RunningOp,
        fixture: &RemoteFixture,
    ) -> RemoteReservation<'op> {
        let common = shared_directory(&fixture.clone()).unwrap();
        tauri::async_runtime::block_on(RemoteReservation::acquire_foreground_when_free(
            &running.0,
            RemoteTarget {
                path: &fixture.path(),
                common: &common,
            },
            || true,
        ))
        .unwrap()
    }
}
