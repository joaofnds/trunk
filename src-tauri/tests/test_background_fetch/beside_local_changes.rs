use serde_json::json;
use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use tauri::{Listener, Manager};
use trunk_lib::state::RunningOp;
use trunk_lib::watcher::{RepoChanged, WatcherState};

use crate::common::application::invoke;
use crate::common::graph_shapes::sig_at;
use crate::fixtures::blocked_worker::{BlockedWorker, FetchEvent};
use crate::fixtures::harness::Harness;
use crate::fixtures::remotes::RemoteFixture;

fn wait_for_worktree_change(events: &Receiver<FetchEvent>, paths: &[&str]) -> RepoChanged {
    loop {
        match events.recv().unwrap() {
            FetchEvent::WorktreeChanged(change)
                if change
                    .paths
                    .iter()
                    .any(|file| paths.contains(&file.as_str())) =>
            {
                return change;
            }
            FetchEvent::WorktreeChanged(_) => {}
            FetchEvent::WorkerBlocked => {
                panic!("the descendant request barrier was reported twice")
            }
            FetchEvent::DescendantExited => {
                panic!("the descendant exited before the local edit was observed")
            }
            FetchEvent::Finished(report) => {
                panic!("the fetch finished before the local edit was observed: {report}")
            }
        }
    }
}

fn assert_local_context_event(change: &RepoChanged, path: &str) {
    assert_eq!(change.repo, path);
    assert!(!change.refs_only);
    assert_eq!(change.graph_revision, None);
}

#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn a_local_edit_remains_observable_while_a_background_fetch_is_blocked() {
    let fixture = RemoteFixture::new();
    let repo = fixture.clone();
    repo.remote("blocked", fixture.remote.path().to_str().unwrap())
        .unwrap();
    let (events, observations) = mpsc::channel();
    let worker = BlockedWorker::setup(events.clone());
    let mut harness = Harness::with_worker(WatcherState::default(), worker.executable.clone());
    harness.open_watched(fixture.clone.path());
    let path = fixture.clone.path().to_str().unwrap().to_owned();
    let worker_caller = harness.caller();
    let worker_path = path.clone();
    let worker_events = events.clone();
    let job = thread::spawn(move || {
        let report = invoke(
            &worker_caller,
            "git_fetch_background",
            json!({ "path": worker_path }),
        )
        .unwrap();
        let _ = worker_events.send(FetchEvent::Finished(report.clone()));
        report
    });
    BlockedWorker::wait_for_request(&observations);
    let watched_path = path.clone();
    harness.app().listen_any("repo-changed", move |event| {
        let change: RepoChanged = serde_json::from_str(event.payload()).unwrap();
        if change.repo == watched_path
            && change
                .paths
                .iter()
                .any(|file| file == "README.md" || file == ".git/index")
        {
            let _ = events.send(FetchEvent::WorktreeChanged(change));
        }
    });

    std::fs::write(
        fixture.clone.path().join("README.md"),
        "edited during fetch\n",
    )
    .unwrap();
    let change = wait_for_worktree_change(&observations, &["README.md"]);
    let unstaged = harness
        .invoke("get_status", json!({ "path": path }))
        .unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new("README.md")).unwrap();
    index.write().unwrap();
    let index_change = wait_for_worktree_change(&observations, &[".git/index"]);
    let staged = harness
        .invoke("get_status", json!({ "path": path }))
        .unwrap();
    let wip = harness
        .invoke("get_wip_diff_stats", json!({ "path": path }))
        .unwrap();
    let held_during_edit = harness
        .app()
        .state::<RunningOp>()
        .0
        .lock()
        .unwrap()
        .busy(&path);
    harness
        .invoke("cancel_remote_op", json!({ "path": path }))
        .unwrap();
    let cancelled = job.join().unwrap();
    BlockedWorker::wait_for_exit(&observations);

    assert_eq!(change.repo, path);
    assert!(change.paths.iter().any(|file| file == "README.md"));
    assert!(!change.refs_only);
    assert_eq!(change.graph_revision, None);
    assert_eq!(index_change.repo, path);
    assert!(index_change.paths.iter().any(|file| file == ".git/index"));
    assert!(!index_change.refs_only);
    assert_eq!(index_change.graph_revision, None);
    assert!(
        unstaged["unstaged"]
            .as_array()
            .unwrap()
            .iter()
            .any(|file| file["path"] == "README.md")
    );
    assert!(
        staged["staged"]
            .as_array()
            .unwrap()
            .iter()
            .any(|file| file["path"] == "README.md")
    );
    assert_eq!(
        staged["unstaged"].as_array().unwrap().as_slice(),
        &[] as &[serde_json::Value]
    );
    assert_eq!(wip["files_changed"], 1);
    assert!(
        held_during_edit,
        "local changes must be delivered before the fetch reservation is released"
    );
    assert_eq!(cancelled["outcome"], "cancelled");
}

#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn head_config_and_stash_changes_remain_observable_while_a_fetch_is_blocked() {
    let fixture = RemoteFixture::new();
    let mut repo = fixture.clone();
    std::fs::write(
        fixture.clone.path().join("README.md"),
        "saved before fetch\n",
    )
    .unwrap();
    let stash = repo
        .stash_save(&sig_at(1_700_100_000), "Saved before fetch", None)
        .unwrap();
    repo.remote("blocked", fixture.remote.path().to_str().unwrap())
        .unwrap();
    let (events, observations) = mpsc::channel();
    let worker = BlockedWorker::setup(events.clone());
    let mut harness = Harness::with_worker(WatcherState::default(), worker.executable.clone());
    harness.open_watched(fixture.clone.path());
    assert!(
        harness.graph(fixture.clone.path())["commits"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["is_stash"] == true && row["oid"] == stash.to_string())
    );
    let path = fixture.clone.path().to_str().unwrap().to_owned();
    let worker_caller = harness.caller();
    let worker_path = path.clone();
    let worker_events = events.clone();
    let job = thread::spawn(move || {
        let report = invoke(
            &worker_caller,
            "git_fetch_background",
            json!({ "path": worker_path }),
        )
        .unwrap();
        let _ = worker_events.send(FetchEvent::Finished(report.clone()));
        report
    });
    BlockedWorker::wait_for_request(&observations);
    let watched_path = path.clone();
    harness.app().listen_any("repo-changed", move |event| {
        let change: RepoChanged = serde_json::from_str(event.payload()).unwrap();
        if change.repo == watched_path
            && change.paths.iter().any(|file| {
                [
                    ".git/HEAD",
                    ".git/config",
                    ".git/refs/stash",
                    ".git/logs/refs/stash",
                ]
                .contains(&file.as_str())
            })
        {
            let _ = events.send(FetchEvent::WorktreeChanged(change));
        }
    });

    repo.set_head_detached(fixture.root).unwrap();
    let head_change = wait_for_worktree_change(&observations, &[".git/HEAD"]);
    let detached = harness
        .invoke(
            "refresh_commit_graph",
            json!({ "path": path, "loaded": 200 }),
        )
        .unwrap();
    repo.config()
        .unwrap()
        .set_str("branch.main.merge", "refs/heads/other")
        .unwrap();
    let config_change = wait_for_worktree_change(&observations, &[".git/config"]);
    let configured = harness
        .invoke("list_refs", json!({ "path": path }))
        .unwrap();
    repo.stash_drop(0).unwrap();
    let stash_change =
        wait_for_worktree_change(&observations, &[".git/refs/stash", ".git/logs/refs/stash"]);
    let without_stash = harness
        .invoke(
            "refresh_commit_graph",
            json!({ "path": path, "loaded": 200 }),
        )
        .unwrap();
    let current_refs = harness
        .invoke("list_refs", json!({ "path": path }))
        .unwrap();
    let expected = serde_json::to_value(
        trunk_git::graph::snapshot(&mut repo, &trunk_git::graph_input::RefVisibility::default())
            .unwrap(),
    )
    .unwrap();
    let held_during_changes = harness
        .app()
        .state::<RunningOp>()
        .0
        .lock()
        .unwrap()
        .busy(&path);
    harness
        .invoke("cancel_remote_op", json!({ "path": path }))
        .unwrap();
    let cancelled = job.join().unwrap();
    BlockedWorker::wait_for_exit(&observations);

    assert_local_context_event(&head_change, &path);
    assert_local_context_event(&config_change, &path);
    assert_local_context_event(&stash_change, &path);
    assert!(repo.head_detached().unwrap());
    assert_eq!(repo.head().unwrap().target(), Some(fixture.root));
    assert_eq!(
        detached["commits"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["oid"] == fixture.root.to_string())
            .unwrap()["column"],
        0
    );
    assert_eq!(
        detached["commits"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|row| row["refs"].as_array().unwrap())
            .find(|reference| reference["name"] == "refs/heads/main")
            .unwrap()["is_head"],
        false,
    );
    assert_eq!(
        configured["local"]
            .as_array()
            .unwrap()
            .iter()
            .find(|branch| branch["name"] == "main")
            .unwrap()["upstream"],
        "origin/other"
    );
    assert_eq!(
        current_refs["stashes"].as_array().unwrap().as_slice(),
        &[] as &[serde_json::Value]
    );
    assert!(
        without_stash["commits"]
            .as_array()
            .unwrap()
            .iter()
            .all(|row| row["is_stash"] == false)
    );
    assert_eq!(without_stash["commits"], expected["commits"]);
    assert_eq!(
        without_stash["commits"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["oid"] == fixture.root.to_string())
            .unwrap()["column"],
        0
    );
    assert!(
        held_during_changes,
        "local Git context changes must be delivered before the blocked fetch is released"
    );
    assert_eq!(cancelled["outcome"], "cancelled");
}
