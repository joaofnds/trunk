use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{App, Listener, Manager};
use trunk_lib::background_fetch::BackgroundFetch;
use trunk_lib::headless::{self, Caller, Headless};
use trunk_lib::state::{CommitCache, GraphRebuild, RefVisibilityState};
use trunk_lib::watcher::{RepoChanged, WatcherState};
use trunk_watch::changes::Paths;

use crate::background_fetch::fixtures::told_changes::ToldChanges;
use crate::common::application::{ApplicationHarness, invoke};

/// Registering a watch waits on fseventsd, which takes tens of seconds while it is
/// busy. This only bounds a stalled test.
const LONGEST_WAIT: Duration = Duration::from_secs(90);

pub(crate) struct Harness {
    pub host: Headless,
    told: ToldChanges,
    pub opened: Vec<String>,
}

impl Harness {
    pub(crate) fn setup() -> Self {
        Self::with_watcher(WatcherState::disabled())
    }

    pub(crate) fn with_watcher(watcher: WatcherState) -> Self {
        Self::boot(ApplicationHarness::setup(env!("CARGO_BIN_EXE_trunk")).with_watcher(watcher))
    }

    pub(crate) fn with_worker(watcher: WatcherState, worker: PathBuf) -> Self {
        Self::boot(
            ApplicationHarness::setup(env!("CARGO_BIN_EXE_trunk"))
                .with_watcher(watcher)
                .with_fetch_worker(worker),
        )
    }

    pub(crate) fn boot(application: ApplicationHarness) -> Self {
        let host = application.boot();
        let told = ToldChanges::default();
        let telling = told.clone();
        host.app().listen_any("repo-changed", move |event| {
            telling.record(serde_json::from_str(event.payload()).unwrap());
        });
        Self {
            host,
            told,
            opened: Vec::new(),
        }
    }

    pub(crate) const fn app(&self) -> &App<headless::Runtime> {
        self.host.app()
    }

    /// A caller another thread can take, to call while this one waits.
    pub(crate) fn caller(&self) -> Caller {
        self.host.caller().clone()
    }

    pub(crate) fn invoke(&self, command: &str, args: Value) -> Result<Value, Value> {
        invoke(self.host.caller(), command, args)
    }

    pub(crate) fn open(&mut self, path: &Path) {
        let path = path.to_str().unwrap();
        self.invoke("open_repo", json!({ "path": path })).unwrap();
        self.opened.push(path.to_owned());
    }

    /// Open `path` and return once its watch is live, so an edit made next is reported.
    pub(crate) fn open_watched(&mut self, path: &Path) {
        let live = RepoChanged::whole_repo(path.to_str().unwrap().into());
        let seen = self.changes().len();

        self.open(path);

        assert!(
            self.told
                .told_within(LONGEST_WAIT, seen, |change| *change == live),
            "the watch reports the whole repository once it is live"
        );
    }

    /// Return once the window has been told that `file` changed.
    pub(crate) fn wait_until_told_of(&self, file: &str) {
        assert!(
            self.told.told_within(LONGEST_WAIT, 0, |change| change
                .paths
                .iter()
                .any(|path| path == file)),
            "the window is told that {file} changed"
        );
    }

    pub(crate) fn close(&self, path: &Path) {
        self.invoke("close_repo", json!({ "path": path.to_str().unwrap() }))
            .unwrap();
    }

    /// Hand the watcher the repository files it would have seen change.
    pub(crate) fn deliver_change(&self, path: &Path, file: &str) {
        let changed = path.canonicalize().unwrap().join(file);
        tauri::async_runtime::block_on(self.app().state::<WatcherState>().deliver_changes(
            &path.to_str().unwrap().into(),
            Paths::of([changed]).unwrap(),
            self.app().handle(),
        ))
        .unwrap();
    }

    pub(crate) fn fetch(&self, path: &Path) -> Value {
        self.invoke(
            "git_fetch_background",
            json!({ "path": path.to_str().unwrap(), "intervalMs": 60_000 }),
        )
        .unwrap()
    }

    /// Set the clock the background fetches read.
    pub(crate) fn set_time_ms(&self, now: u64) {
        self.app().state::<BackgroundFetch>().set_time_ms(now);
    }

    pub(crate) fn graph(&self, path: &Path) -> Value {
        self.invoke(
            "get_commit_graph",
            json!({ "path": path.to_str().unwrap(), "offset": 0 }),
        )
        .unwrap()
    }

    pub(crate) fn snapshot(&self, path: &Path) -> trunk_git::graph_input::GraphSnapshot {
        self.app()
            .state::<CommitCache>()
            .snapshot(&path.to_str().unwrap().into())
            .unwrap()
    }

    pub(crate) fn reconcile(&self, path: &Path) -> Option<trunk_lib::state::ReconciledGraph> {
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
                path.to_str().unwrap().into(),
                trunk_lib::state::OpenRepo::new(path.to_path_buf()),
            ),
        )
        .unwrap()
    }

    pub(crate) fn changes(&self) -> Vec<RepoChanged> {
        self.told.all()
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        for path in &self.opened {
            let _ = self.invoke("close_repo", json!({ "path": path }));
        }
    }
}
