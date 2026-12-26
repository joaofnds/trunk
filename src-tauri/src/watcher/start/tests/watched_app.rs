use std::sync::{Arc, Mutex};

use tauri::Manager;
use tauri::test::{mock_context, noop_assets};
use tempfile::TempDir;

use super::registrations::{Registration, registering};
use crate::application::{Backend, fixture};
use crate::repo_changed::RepoChanged;
use crate::repo_changed::tests::reports::reported_changes;
use crate::repo_path::RepoPath;
use crate::watcher::start::{
    WATCH_UNAVAILABLE, WatchUnavailable, watch_in_background_with_registration,
};
use crate::watcher::watches::WatcherState;

pub(super) fn app_with(state: WatcherState) -> tauri::App<tauri::test::MockRuntime> {
    let backend = Backend {
        watcher: state,
        ..fixture::backend()
    };

    fixture::builder(backend)
        .build(mock_context(noop_assets()))
        .unwrap()
}

pub(super) fn repository() -> (TempDir, RepoPath) {
    let directory = tempfile::tempdir().unwrap();
    git2::Repository::init(directory.path()).unwrap();
    let path = RepoPath::from(directory.path().to_str().unwrap());

    (directory, path)
}

pub(super) fn recorded(app: &tauri::App<tauri::test::MockRuntime>) -> Vec<RepoPath> {
    app.state::<WatcherState>()
        .watches
        .lock()
        .unwrap()
        .live_repositories()
}

pub(super) fn unwatched_reports(
    app: &tauri::App<tauri::test::MockRuntime>,
) -> Arc<Mutex<Vec<WatchUnavailable>>> {
    let reports = Arc::new(Mutex::new(Vec::new()));
    let reported = Arc::clone(&reports);
    tauri::Listener::listen(app.handle(), WATCH_UNAVAILABLE.name, move |event| {
        reported
            .lock()
            .unwrap()
            .push(serde_json::from_str(event.payload()).unwrap());
    });

    reports
}

pub(super) fn start(
    app: &tauri::App<tauri::test::MockRuntime>,
    repo: &RepoPath,
    register: impl Registration,
) -> Option<std::thread::JoinHandle<()>> {
    watch_in_background_with_registration(repo.clone(), app.handle().clone(), register).unwrap()
}

pub(super) fn watched(app: &tauri::App<tauri::test::MockRuntime>, repo: &RepoPath) {
    let reports = reported_changes(app);
    start(app, repo, registering()).unwrap();

    assert_eq!(
        reports.recv().unwrap(),
        RepoChanged::whole_repo(repo.clone())
    );
}

pub(super) fn refused(
    app: &tauri::App<tauri::test::MockRuntime>,
    repo: &RepoPath,
    register: impl Registration,
) {
    start(app, repo, register).unwrap().join().unwrap();
}
