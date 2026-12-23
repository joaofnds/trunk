use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use tauri::{App, Listener, Manager};
use trunk_lib::background_fetch::BackgroundFetch;
use trunk_lib::headless::{self, Caller, Headless};
use trunk_lib::state::{CommitCache, GraphRebuild, RefVisibilityState};
use trunk_lib::watcher::{RepoChanged, WatcherState};
use trunk_watch::changes::Paths;

use crate::common::application::{ApplicationHarness, invoke};

pub struct Harness {
    pub host: Headless,
    pub changes: Arc<Mutex<Vec<RepoChanged>>>,
    pub opened: Vec<String>,
}

impl Harness {
    pub fn setup() -> Self {
        Self::with_watcher(WatcherState::disabled())
    }

    pub fn with_watcher(watcher: WatcherState) -> Self {
        Self::boot(ApplicationHarness::setup(env!("CARGO_BIN_EXE_trunk")).with_watcher(watcher))
    }

    pub fn with_worker(watcher: WatcherState, worker: PathBuf) -> Self {
        Self::boot(
            ApplicationHarness::setup(env!("CARGO_BIN_EXE_trunk"))
                .with_watcher(watcher)
                .with_fetch_worker(worker),
        )
    }

    pub fn boot(application: ApplicationHarness) -> Self {
        let host = application.boot();
        let changes = Arc::new(Mutex::new(Vec::new()));
        let recorded = Arc::clone(&changes);
        host.app().listen_any("repo-changed", move |event| {
            recorded
                .lock()
                .unwrap()
                .push(serde_json::from_str(event.payload()).unwrap());
        });
        Self {
            host,
            changes,
            opened: Vec::new(),
        }
    }

    pub const fn app(&self) -> &App<headless::Runtime> {
        self.host.app()
    }

    /// A caller another thread can take, to call while this one waits.
    pub fn caller(&self) -> Caller {
        self.host.caller().clone()
    }

    pub fn invoke(&self, command: &str, args: Value) -> Result<Value, Value> {
        invoke(self.host.caller(), command, args)
    }

    pub fn open(&mut self, path: &Path) {
        let path = path.to_str().unwrap();
        self.invoke("open_repo", json!({ "path": path })).unwrap();
        self.opened.push(path.to_owned());
    }

    /// Open `path` and return once its watch is live, so an edit made next is reported.
    pub fn open_watched(&mut self, path: &Path) {
        let (watching, live) = std::sync::mpsc::channel();
        let watched = path.to_str().unwrap().to_owned();
        let listener = self.app().listen_any("repo-changed", move |event| {
            let change: RepoChanged = serde_json::from_str(event.payload()).unwrap();
            if change == RepoChanged::whole_repo(watched.clone()) {
                let _ = watching.send(());
            }
        });

        self.open(path);
        // Registering the watch waits on fseventsd, which takes tens of seconds while it
        // is busy. The timeout only bounds a stalled test.
        live.recv_timeout(std::time::Duration::from_secs(90))
            .expect("the watch reports the whole repository once it is live");
        self.app().unlisten(listener);
    }

    /// Hear when the window is told that `file` changed.
    pub fn told_of(&self, file: &'static str) -> Receiver<()> {
        let (told, heard) = std::sync::mpsc::channel();
        self.app().listen_any("repo-changed", move |event| {
            let change: RepoChanged = serde_json::from_str(event.payload()).unwrap();
            if change.paths.iter().any(|path| path == file) {
                let _ = told.send(());
            }
        });
        heard
    }

    pub fn close(&self, path: &Path) {
        self.invoke("close_repo", json!({ "path": path.to_str().unwrap() }))
            .unwrap();
    }

    /// Hand the watcher the repository files it would have seen change.
    pub fn deliver_change(&self, path: &Path, file: &str) {
        let changed = path.canonicalize().unwrap().join(file);
        tauri::async_runtime::block_on(self.app().state::<WatcherState>().deliver_changes(
            path,
            Paths::of([changed]).unwrap(),
            self.app().handle(),
        ))
        .unwrap();
    }

    pub fn fetch(&self, path: &Path) -> Value {
        self.invoke(
            "git_fetch_background",
            json!({ "path": path.to_str().unwrap() }),
        )
        .unwrap()
    }

    /// Set the clock the background fetches read.
    pub fn set_time_ms(&self, now: u64) {
        self.app().state::<BackgroundFetch>().set_time_ms(now);
    }

    pub fn graph(&self, path: &Path) -> Value {
        self.invoke(
            "get_commit_graph",
            json!({ "path": path.to_str().unwrap(), "offset": 0 }),
        )
        .unwrap()
    }

    pub fn snapshot(&self, path: &Path) -> trunk_git::graph_input::GraphSnapshot {
        self.app()
            .state::<CommitCache>()
            .snapshot(path.to_str().unwrap())
            .unwrap()
    }

    pub fn reconcile(&self, path: &Path) -> Option<trunk_lib::state::ReconciledGraph> {
        let cache = self.app().state::<CommitCache>();
        let visibility = self.app().state::<RefVisibilityState>();
        tauri::async_runtime::block_on(
            GraphRebuild::new(
                trunk_lib::activity::ActivityState::default()
                    .acquire()
                    .unwrap(),
                &cache,
                &visibility,
            )
            .reconcile_refs(
                path.to_str().unwrap().to_owned(),
                trunk_lib::state::OpenRepo::new(path.to_path_buf()),
            ),
        )
        .unwrap()
    }

    pub fn changes(&self) -> Vec<RepoChanged> {
        self.changes.lock().unwrap().clone()
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        for path in &self.opened {
            let _ = self.invoke("close_repo", json!({ "path": path }));
        }
    }
}
