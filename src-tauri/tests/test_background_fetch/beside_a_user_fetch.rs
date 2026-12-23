use serde_json::{Value, json};
use std::sync::mpsc::{self, Receiver};
use std::thread::{self, JoinHandle};
use tauri::Manager;
use trunk_lib::state::RunningOp;
use trunk_lib::watcher::WatcherState;

use crate::common::application::invoke;
use crate::fixtures::blocked_worker::{BlockedWorker, FetchEvent};
use crate::fixtures::harness::Harness;
use crate::fixtures::remotes::RemoteFixture;

/// A background fetch held on its blocked remote, and a user fetch of the same
/// repository started behind it.
struct UserFetchBehindBackground {
    _fixture: RemoteFixture,
    harness: Harness,
    worker: BlockedWorker,
    observations: Receiver<FetchEvent>,
    path: String,
    background: JoinHandle<Value>,
    user: JoinHandle<Result<Value, Value>>,
}

impl UserFetchBehindBackground {
    fn start() -> Self {
        let fixture = RemoteFixture::new();
        fixture
            .clone()
            .remote("blocked", fixture.remote.path().to_str().unwrap())
            .unwrap();
        let (events, observations) = mpsc::channel();
        let worker = BlockedWorker::setup(events);
        let mut harness = Harness::with_worker(WatcherState::disabled(), worker.executable.clone());
        harness.open(fixture.clone.path());
        let path = fixture.clone.path().to_str().unwrap().to_owned();
        let caller = harness.caller();
        let background_path = path.clone();
        let background = thread::spawn(move || {
            invoke(
                &caller,
                "git_fetch_background",
                json!({ "path": background_path }),
            )
            .unwrap()
        });
        BlockedWorker::wait_for_request(&observations);
        let caller = harness.caller();
        let user_path = path.clone();
        let user =
            thread::spawn(move || invoke(&caller, "git_fetch", json!({ "path": user_path })));
        let running = harness.app().state::<RunningOp>();
        tauri::async_runtime::block_on(trunk_lib::remote_ops::RemoteOps::until_waiting(
            &running.0, &path,
        ));

        Self {
            _fixture: fixture,
            harness,
            worker,
            observations,
            path,
            background,
            user,
        }
    }
}

#[test]
fn a_user_fetch_started_during_a_background_fetch_runs_once_it_ends() {
    let started = UserFetchBehindBackground::start();

    started.worker.release();
    let user = started.user.join().unwrap();
    started.background.join().unwrap();
    BlockedWorker::wait_for_exit(&started.observations);

    assert!(user.is_ok(), "{user:?}");
}

#[test]
fn cancelling_a_user_fetch_that_waits_leaves_the_background_fetch_running() {
    let started = UserFetchBehindBackground::start();

    started
        .harness
        .invoke("cancel_remote_op", json!({ "path": started.path }))
        .unwrap();
    let user = started.user.join().unwrap();

    assert_eq!(user.unwrap_err()["code"], "cancelled");
    assert!(
        started
            .harness
            .app()
            .state::<RunningOp>()
            .0
            .lock()
            .unwrap()
            .busy(&started.path)
    );
    started.worker.release();
    started.background.join().unwrap();
    BlockedWorker::wait_for_exit(&started.observations);
}
