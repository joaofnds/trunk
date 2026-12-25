use serde_json::{Value, json};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use tauri::{Listener, Manager};
use trunk_lib::state::RunningOp;
use trunk_lib::watcher::{RepoChanged, WatcherState};

use crate::background_fetch::fixtures::blocked_worker::{BlockedWorker, FetchEvent};
use crate::background_fetch::fixtures::harness::Harness;
use crate::background_fetch::fixtures::remotes::RemoteFixture;
use crate::common::application::invoke;

/// A background fetch of an open clone, held in its worker until it is cancelled or released.
pub(crate) struct BlockedFetch {
    pub harness: Harness,
    worker: BlockedWorker,
    observations: Receiver<FetchEvent>,
    events: Sender<FetchEvent>,
    pub fixture: RemoteFixture,
    path: String,
    running: Option<JoinHandle<Value>>,
}

impl BlockedFetch {
    /// Hold the fetch at the clone's remote named `blocked`.
    pub(crate) fn at_a_remote(fixture: RemoteFixture) -> Self {
        let mut held = Self::opening(fixture, WatcherState::disabled(), BlockedWorker::setup);
        held.harness.open(Path::new(&held.path));
        held.start();
        held
    }

    /// Hold the fetch at the clone's remote named `blocked`, with the clone's watch live.
    pub(crate) fn at_a_remote_while_watched(fixture: RemoteFixture) -> Self {
        let mut held = Self::opening(fixture, WatcherState::default(), BlockedWorker::setup);
        held.harness.open_watched(Path::new(&held.path));
        held.start();
        held.observe_changes();
        held
    }

    /// Hold the fetch before its worker reads a remote, in the user's login shell.
    pub(crate) fn in_the_login_shell(fixture: RemoteFixture) -> Self {
        let mut held = Self::opening(
            fixture,
            WatcherState::disabled(),
            BlockedWorker::shell_setup,
        );
        held.harness.open(Path::new(&held.path));
        held.start();
        held
    }

    fn opening(
        fixture: RemoteFixture,
        watcher: WatcherState,
        worker: fn(Sender<FetchEvent>) -> BlockedWorker,
    ) -> Self {
        let (events, observations) = mpsc::channel();
        let worker = worker(events.clone());
        let harness = Harness::with_worker(watcher, worker.executable.clone());
        let path = fixture.clone.path().to_str().unwrap().to_owned();
        Self {
            harness,
            worker,
            observations,
            events,
            fixture,
            path,
            running: None,
        }
    }

    fn start(&mut self) {
        let caller = self.harness.caller();
        let path = self.path.clone();
        let events = self.events.clone();
        self.running = Some(thread::spawn(move || {
            let report = invoke(
                &caller,
                "git_fetch_background",
                json!({ "path": path, "intervalMs": 60_000 }),
            )
            .unwrap();
            let _ = events.send(FetchEvent::Finished(report.clone()));
            report
        }));
        BlockedWorker::wait_for_request(&self.observations);
    }

    fn observe_changes(&self) {
        let path = self.path.clone();
        let events = self.events.clone();
        self.harness.app().listen_any("repo-changed", move |event| {
            let change: RepoChanged = serde_json::from_str(event.payload()).unwrap();
            if change.repo == path {
                let _ = events.send(FetchEvent::WorktreeChanged(change));
            }
        });
    }

    pub(crate) fn path(&self) -> &str {
        &self.path
    }

    pub(crate) fn holds_the_repository(&self) -> bool {
        self.harness
            .app()
            .state::<RunningOp>()
            .0
            .lock()
            .unwrap()
            .busy(&self.path)
    }

    /// Wait for the window to be told that one of `files` changed.
    pub(crate) fn next_change_to(&self, files: &[&str]) -> RepoChanged {
        loop {
            match self.observations.recv().unwrap() {
                FetchEvent::WorktreeChanged(change)
                    if change
                        .paths
                        .iter()
                        .any(|file| files.contains(&file.as_str())) =>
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

    /// Wait until a remote operation of the user's queues behind the held fetch.
    pub(crate) fn until_another_waits(&self) {
        let running = self.harness.app().state::<RunningOp>();
        tauri::async_runtime::block_on(trunk_lib::remote_ops::RemoteOps::until_waiting(
            &running.0, &self.path,
        ));
    }

    pub(crate) fn cancel(&mut self) -> Value {
        self.harness
            .invoke("cancel_remote_op", json!({ "path": self.path }))
            .unwrap();
        self.finished()
    }

    /// Let the blocked remote answer.
    pub(crate) fn release(&mut self) -> Value {
        self.worker.release();
        self.finished()
    }

    /// Close the repository and open it again before the closed one's fetch has ended.
    pub(crate) fn reopen_repository(&mut self) -> Value {
        self.harness
            .invoke("close_repo", json!({ "path": self.path }))
            .unwrap();
        self.harness.open(Path::new(&self.path));
        self.finished()
    }

    fn finished(&mut self) -> Value {
        let report = self.running.take().unwrap().join().unwrap();
        BlockedWorker::wait_for_exit(&self.observations);
        report
    }
}

impl Drop for BlockedFetch {
    fn drop(&mut self) {
        let Some(running) = self.running.take() else {
            return;
        };

        let _ = self
            .harness
            .invoke("cancel_remote_op", json!({ "path": self.path }));
        let _ = running.join();
    }
}
