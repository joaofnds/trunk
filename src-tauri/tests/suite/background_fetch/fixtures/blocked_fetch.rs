use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};

use serde_json::{Value, json};
use tauri::{Listener, Manager};
use trunk_lib::repo_changed::RepoChanged;
use trunk_lib::repo_path::RepoPath;
use trunk_lib::state::RunningOp;
use trunk_lib::watcher::WatcherState;

use crate::background_fetch::fixtures::blocked_remote::{BlockedRemote, FetchEvent};
use crate::background_fetch::fixtures::harness::Harness;
use crate::background_fetch::fixtures::remotes::RemoteFixture;
use crate::common::application::invoke;
use crate::common::changed_files::files_in;

pub(crate) struct BlockedFetch {
    pub harness: Harness,
    remote: BlockedRemote,
    observations: Receiver<FetchEvent>,
    events: Sender<FetchEvent>,
    pub fixture: RemoteFixture,
    path: RepoPath,
    running: Option<JoinHandle<Value>>,
}

impl BlockedFetch {
    pub(crate) fn at_a_remote(fixture: RemoteFixture) -> Self {
        let mut held = Self::opening(fixture, WatcherState::disabled());
        held.harness.open(held.path.location());
        held.start();

        held
    }

    pub(crate) fn at_a_remote_while_watched(fixture: RemoteFixture) -> Self {
        let mut held = Self::opening(fixture, WatcherState::default());
        held.harness.open_watched(held.path.location());
        held.start();
        held.observe_changes();

        held
    }

    fn opening(fixture: RemoteFixture, watcher: WatcherState) -> Self {
        let (events, observations) = mpsc::channel();
        let remote = BlockedRemote::setup(events.clone());
        fixture.reach_blocked_through(&remote.upload_pack());
        let harness = Harness::with_watcher(watcher);
        let path = fixture.path();

        Self {
            harness,
            remote,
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
        BlockedRemote::wait_until_reached(&self.observations);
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

    pub(crate) const fn path(&self) -> &RepoPath {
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

    pub(crate) fn next_change_to(&self, files: &[&str]) -> RepoChanged {
        loop {
            match self.observations.recv().unwrap() {
                FetchEvent::WorktreeChanged(change)
                    if files_in(&change)
                        .iter()
                        .any(|file| files.contains(&file.as_str())) =>
                {
                    return change;
                }
                FetchEvent::WorktreeChanged(_) => {}
                FetchEvent::RemoteReached => panic!("the remote was reached twice"),
                FetchEvent::RemoteExited => {
                    panic!("the remote exited before the local edit was observed")
                }
                FetchEvent::Finished(report) => {
                    panic!("the fetch finished before the local edit was observed: {report}")
                }
            }
        }
    }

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

    pub(crate) fn release(&mut self) -> Value {
        self.fixture.reach_blocked_directly();
        self.remote.release();

        self.finished()
    }

    pub(crate) fn reopen_repository(&mut self) -> Value {
        self.harness
            .invoke("close_repo", json!({ "path": self.path }))
            .unwrap();
        self.harness.open(self.path.location());

        self.finished()
    }

    fn finished(&mut self) -> Value {
        let report = self.running.take().unwrap().join().unwrap();
        BlockedRemote::wait_for_exit(&self.observations);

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
