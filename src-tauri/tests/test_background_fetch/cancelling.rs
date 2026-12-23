use serde_json::json;
use std::sync::mpsc;
use std::thread;
use tauri::Manager;
use trunk_git::error::Code;
use trunk_lib::state::{CommitCache, RunningOp};
use trunk_lib::watcher::WatcherState;

use crate::common::application::invoke;
use crate::fixtures::blocked_worker::{BlockedWorker, FetchEvent};
use crate::fixtures::graph::head_oid;
use crate::fixtures::harness::Harness;
use crate::fixtures::remotes::{RemoteFixture, remote_outcome};

#[test]
fn cancellation_covers_a_worker_blocked_in_login_shell_initialization() {
    let fixture = RemoteFixture::new();
    let (events, observations) = mpsc::channel();
    let worker = BlockedWorker::shell_setup(events.clone());
    let mut harness = Harness::with_worker(WatcherState::disabled(), worker.executable.clone());
    harness.open(fixture.clone.path());
    let path = fixture.clone.path().to_str().unwrap().to_owned();
    let caller = harness.caller();
    let worker_path = path.clone();
    let job = thread::spawn(move || {
        let report = invoke(
            &caller,
            "git_fetch_background",
            json!({"path": worker_path}),
        )
        .unwrap();
        let _ = events.send(FetchEvent::Finished(report.clone()));
        report
    });
    BlockedWorker::wait_for_request(&observations);
    let activity = harness.app().state::<trunk_lib::activity::ActivityState>();
    assert_eq!(activity.begin_prepare().unwrap_err().code, Code::UpdateBusy);

    harness
        .invoke("cancel_remote_op", json!({"path": path}))
        .unwrap();
    let report = job.join().unwrap();
    BlockedWorker::wait_for_exit(&observations);

    let token = activity.begin_prepare().unwrap();
    activity.cancel_prepare(&token).unwrap();

    assert_eq!(report["outcome"], "cancelled");
    assert!(
        !harness
            .app()
            .state::<RunningOp>()
            .0
            .lock()
            .unwrap()
            .busy(&path)
    );
}

#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn closing_a_blocked_fetch_cannot_publish_or_freshen_the_reopened_session() {
    let fixture = RemoteFixture::new();
    let repo = fixture.clone();
    repo.remote("blocked", fixture.remote.path().to_str().unwrap())
        .unwrap();
    let (events, observations) = mpsc::channel();
    let worker = BlockedWorker::setup(events.clone());
    let mut harness = Harness::with_worker(WatcherState::disabled(), worker.executable.clone());
    harness.open(fixture.clone.path());
    let path = fixture.clone.path().to_str().unwrap().to_owned();
    let old_session = harness
        .app()
        .state::<CommitCache>()
        .session_id(&path)
        .unwrap();
    let caller = harness.caller();
    let worker_path = path.clone();
    let job = thread::spawn(move || {
        let report = invoke(
            &caller,
            "git_fetch_background",
            json!({"path": worker_path}),
        )
        .unwrap();
        let _ = events.send(FetchEvent::Finished(report.clone()));
        report
    });
    BlockedWorker::wait_for_request(&observations);

    harness.invoke("close_repo", json!({"path": path})).unwrap();
    harness.open(fixture.clone.path());
    let reopened = harness.snapshot(fixture.clone.path());
    let reopened_session = harness
        .app()
        .state::<CommitCache>()
        .session_id(&path)
        .unwrap();
    let cancelled = job.join().unwrap();
    BlockedWorker::wait_for_exit(&observations);
    repo.remote_delete("blocked").unwrap();
    let checked = harness.fetch(fixture.clone.path());

    assert_ne!(old_session, reopened_session);
    assert_eq!(cancelled["outcome"], "cancelled");
    assert_eq!(cancelled["graph_rebuilds"], 0);
    assert_eq!(remote_outcome(&checked, "origin")["outcome"], "unchanged");
    assert!(remote_outcome(&checked, "origin")["last_success_ms"].is_u64());
    assert!(
        harness
            .changes()
            .iter()
            .all(|change| change.graph_revision.is_some())
    );
    assert!(reopened_session > old_session);
    assert_eq!(
        head_oid(&serde_json::to_value(&reopened).unwrap()),
        fixture.root.to_string()
    );
}

#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn cancellation_survives_a_fetch_metadata_repair_failure() {
    let fixture = RemoteFixture::new();
    let repo = fixture.clone();
    repo.remote_delete("origin").unwrap();
    repo.remote("aaa", fixture.remote.path().to_str().unwrap())
        .unwrap();
    repo.remote("blocked", fixture.remote.path().to_str().unwrap())
        .unwrap();
    repo.remote("zzz", fixture.remote.path().to_str().unwrap())
        .unwrap();
    let (events, observations) = mpsc::channel();
    let worker = BlockedWorker::setup(events.clone());
    let mut harness = Harness::with_worker(WatcherState::disabled(), worker.executable.clone());
    harness.open(fixture.clone.path());
    let path = fixture.clone.path().to_str().unwrap().to_owned();
    let caller = harness.caller();
    let worker_path = path.clone();
    let job = thread::spawn(move || {
        let report = invoke(
            &caller,
            "git_fetch_background",
            json!({ "path": worker_path }),
        )
        .unwrap();
        let _ = events.send(FetchEvent::Finished(report.clone()));
        report
    });
    BlockedWorker::wait_for_request(&observations);
    let metadata = repo.path().join("FETCH_HEAD");
    assert_ne!(std::fs::read(&metadata).unwrap(), [] as [u8; 0]);
    std::fs::remove_file(&metadata).unwrap();
    std::fs::create_dir(&metadata).unwrap();
    harness
        .invoke("cancel_remote_op", json!({ "path": path }))
        .unwrap();
    let report = job.join().unwrap();
    BlockedWorker::wait_for_exit(&observations);

    assert_eq!(report["outcome"], "cancelled");
    let remotes = report["remotes"].as_array().unwrap();
    assert_eq!(
        remotes.len(),
        2,
        "cancellation must not start the last remote"
    );
    assert_eq!(remotes[1]["remote"], "blocked");
    assert_eq!(remotes[1]["outcome"], "cancelled");
    assert_eq!(remotes[1]["error_code"], "cancelled");
    assert_eq!(remotes[1]["metadata_error_code"], "fetch_head_error");
    assert!(remotes[1]["metadata_error_message"].is_string());
    assert!(
        !harness
            .app()
            .state::<RunningOp>()
            .0
            .lock()
            .unwrap()
            .busy(&path)
    );
}

#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn cancellation_joins_a_blocked_worker_and_its_descendant_before_the_next_job() {
    let fixture = RemoteFixture::new();
    let other = RemoteFixture::new();
    let repo = fixture.clone();
    repo.remote("blocked", fixture.remote.path().to_str().unwrap())
        .unwrap();
    let (events, observations) = mpsc::channel();
    let worker = BlockedWorker::setup(events.clone());
    let mut harness = Harness::with_worker(WatcherState::disabled(), worker.executable.clone());
    harness.open(fixture.clone.path());
    harness.open(other.clone.path());
    let path = fixture.clone.path().to_str().unwrap().to_owned();
    let worker_caller = harness.caller();
    let worker_path = path.clone();
    let job = thread::spawn(move || {
        let report = invoke(
            &worker_caller,
            "git_fetch_background",
            json!({ "path": worker_path }),
        )
        .unwrap();
        let _ = events.send(FetchEvent::Finished(report.clone()));
        report
    });
    BlockedWorker::wait_for_request(&observations);
    assert!(
        harness
            .app()
            .state::<RunningOp>()
            .0
            .lock()
            .unwrap()
            .busy(&path)
    );

    let busy = harness.fetch(fixture.clone.path());
    let other_busy = harness.fetch(other.clone.path());
    harness
        .invoke("cancel_remote_op", json!({ "path": path }))
        .unwrap();
    let cancelled = job.join().unwrap();
    BlockedWorker::wait_for_exit(&observations);
    repo.remote_delete("blocked").unwrap();
    let next = harness.fetch(fixture.clone.path());

    assert_eq!(busy["outcome"], "skipped_busy");
    assert_eq!(other_busy["outcome"], "skipped_busy");
    assert_eq!(cancelled["outcome"], "cancelled");
    assert_eq!(cancelled["remotes"][0]["outcome"], "cancelled");
    assert!(
        !harness
            .app()
            .state::<RunningOp>()
            .0
            .lock()
            .unwrap()
            .busy(&path)
    );
    assert_eq!(
        next["outcome"], "changed",
        "removing the blocked remote invalidates the captured fetch mappings"
    );
    assert_eq!(next["remotes"][0]["outcome"], "unchanged");
    assert!(next["remotes"][0]["last_success_ms"].is_u64());
}
