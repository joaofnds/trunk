use serde_json::{Value, json};
use std::path::Path;
use tauri::Manager;
use trunk_lib::watcher::{RepoChanged, WatcherState};
use trunk_watch::changes::Paths;

use crate::fixtures::harness::Harness;
use crate::fixtures::remotes::RemoteFixture;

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
            repo: path.to_str().unwrap().to_owned(),
            paths: Vec::new(),
            graph_revision: graph["revision"].as_u64(),
            refs_only: true,
            command_completed: false,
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
fn completed_fetch_and_drained_watcher_delivery_publish_each_ref_change_once() {
    let fixture = RemoteFixture::new();
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());
    fixture.advance_main();
    let observed_root = fixture.clone.path().canonicalize().unwrap();

    let fetched = harness.fetch(fixture.clone.path());
    let watcher = harness.app().state::<WatcherState>();
    tauri::async_runtime::block_on(watcher.deliver_changes(
        fixture.clone.path(),
        Paths::of([observed_root.join(".git/refs/remotes/origin/main")]).unwrap(),
        harness.app().handle(),
    ))
    .unwrap();

    assert_eq!(fetched["graph_rebuilds"], 1);
    assert_eq!(harness.changes().len(), 1);

    fixture
        .clone()
        .reference(
            "refs/heads/terminal",
            fixture.root,
            false,
            "terminal update",
        )
        .unwrap();
    tauri::async_runtime::block_on(watcher.deliver_changes(
        fixture.clone.path(),
        Paths::of([observed_root.join(".git/refs/heads/terminal")]).unwrap(),
        harness.app().handle(),
    ))
    .unwrap();
    let projected = harness.graph(fixture.clone.path());

    assert_eq!(harness.changes().len(), 2);
    assert!(
        projected["commits"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|row| row["refs"].as_array().unwrap())
            .any(|reference| reference["name"] == "refs/heads/terminal")
    );

    let unchanged = harness.fetch(fixture.clone.path());
    tauri::async_runtime::block_on(watcher.deliver_changes(
        fixture.clone.path(),
        Paths::of([observed_root.join(".git/refs/remotes/origin/main")]).unwrap(),
        harness.app().handle(),
    ))
    .unwrap();

    assert_eq!(unchanged["outcome"], "unchanged");
    assert_eq!(unchanged["graph_rebuilds"], 0);
    assert_eq!(harness.changes().len(), 2);
}

#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn terminal_ref_changes_publish_while_a_foreground_owner_is_held() {
    let fixture = RemoteFixture::new();
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());
    let path = fixture.clone.path().to_str().unwrap().to_owned();
    let repo = fixture.clone();
    let common = repo
        .commondir()
        .canonicalize()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let running = harness.app().state::<trunk_lib::state::RunningOp>();
    let owner = tauri::async_runtime::block_on(
        trunk_lib::remote_ops::RemoteReservation::acquire_foreground_when_free(
            &running.0,
            trunk_lib::remote_ops::RemoteTarget {
                path: &path,
                common: &common,
            },
            || true,
        ),
    )
    .unwrap();
    let prior = harness.graph(fixture.clone.path())["revision"]
        .as_u64()
        .unwrap();
    repo.reference(
        "refs/heads/terminal",
        fixture.existing,
        false,
        "terminal edit",
    )
    .unwrap();
    let observed_root = fixture.clone.path().canonicalize().unwrap();
    let watcher = harness.app().state::<WatcherState>();
    tauri::async_runtime::block_on(async {
        tokio::time::timeout(
            std::time::Duration::from_secs(10),
            watcher.deliver_changes(
                fixture.clone.path(),
                Paths::of([observed_root.join(".git/refs/heads/terminal")]).unwrap(),
                harness.app().handle(),
            ),
        )
        .await
        .expect("terminal refs must publish before foreground completion")
        .unwrap();
    });
    let change = harness
        .changes()
        .into_iter()
        .find(|change| {
            change.repo == path
                && change
                    .graph_revision
                    .is_some_and(|revision| revision > prior)
        })
        .expect("terminal refs must publish before foreground completion");

    assert!(change.refs_only);
    assert!(change.graph_revision.unwrap() > prior);
    assert!(running.0.lock().unwrap().busy(&path));
    assert!(
        harness.graph(fixture.clone.path())["commits"]
            .as_array()
            .unwrap()
            .iter()
            .any(|commit| commit["refs"]
                .as_array()
                .unwrap()
                .iter()
                .any(|label| label["name"] == "refs/heads/terminal"))
    );
    drop(owner);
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
    assert_eq!(
        fixture
            .clone()
            .find_reference("refs/remotes/origin/main")
            .unwrap()
            .target(),
        Some(oid)
    );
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
    assert_eq!(
        fixture
            .clone()
            .find_reference("refs/remotes/origin/main")
            .unwrap()
            .target(),
        Some(fixture.existing)
    );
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
    let stats = harness.invoke("get_commit_stats", json!({ "path": fixture.clone.path().to_str().unwrap(), "offset": 0, "revision": old_revision }));
    let current = harness
        .invoke(
            "get_commit_graph",
            json!({ "path": fixture.clone.path().to_str().unwrap(), "offset": 0, "loaded": 400 }),
        )
        .unwrap();

    assert!(
        harness.changes().is_empty(),
        "revision fencing must work before an event is emitted"
    );
    assert!(published.revision > old_revision);
    assert_eq!(page.unwrap_err()["code"], "graph_changed");
    assert_eq!(stats.unwrap_err()["code"], "graph_changed");
    assert_eq!(current["revision"], published.revision);
    assert_eq!(current["commits"].as_array().unwrap().len(), 2);
}
