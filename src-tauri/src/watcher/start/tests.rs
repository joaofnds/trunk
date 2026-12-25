use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tauri::test::{mock_context, noop_assets};
use tempfile::TempDir;

use super::*;
use crate::application::{Backend, fixture};
use crate::repo_path::fixture::REPO;
use crate::watcher::{REPO_CHANGED, RepoChanged};

/// How long a held registration waits for its release. It bounds a stalled
/// test and never decides a pass.
const STALL: Duration = Duration::from_secs(10);

trait Registration:
    FnOnce(&mut RecommendedWatcher, &[PathBuf]) -> notify::Result<()> + Send + 'static
{
}

impl<F> Registration for F where
    F: FnOnce(&mut RecommendedWatcher, &[PathBuf]) -> notify::Result<()> + Send + 'static
{
}

fn app_with(state: WatcherState) -> tauri::App<tauri::test::MockRuntime> {
    let backend = Backend {
        watcher: state,
        ..fixture::backend()
    };

    fixture::builder(backend)
        .build(mock_context(noop_assets()))
        .unwrap()
}

/// An empty repository and the path a watch of it is asked for by.
fn repository() -> (TempDir, RepoPath) {
    let directory = tempfile::tempdir().unwrap();
    git2::Repository::init(directory.path()).unwrap();
    let path = RepoPath::from(directory.path().to_str().unwrap());

    (directory, path)
}

fn recorded(app: &tauri::App<tauri::test::MockRuntime>) -> Vec<RepoPath> {
    app.state::<WatcherState>()
        .watches
        .lock()
        .unwrap()
        .live_repositories()
}

/// The repositories `app` tells its subscribers changed, as it tells them.
fn changed_reports(app: &tauri::App<tauri::test::MockRuntime>) -> Receiver<RepoChanged> {
    let (reported, reports) = mpsc::channel();
    tauri::Listener::listen(app.handle(), REPO_CHANGED.name, move |event| {
        let _ = reported.send(serde_json::from_str(event.payload()).unwrap());
    });

    reports
}

fn unwatched_reports(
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

fn start(
    app: &tauri::App<tauri::test::MockRuntime>,
    repo: &RepoPath,
    register: impl Registration,
) -> Option<std::thread::JoinHandle<()>> {
    watch_in_background_with_registration(repo.clone(), app.handle().clone(), register).unwrap()
}

/// Watches `repo` and returns once the watch is live, which it tells by reporting the
/// whole repository as changed.
fn watched(app: &tauri::App<tauri::test::MockRuntime>, repo: &RepoPath) {
    let reports = changed_reports(app);
    start(app, repo, registering()).unwrap();

    assert_eq!(
        reports.recv().unwrap(),
        RepoChanged::whole_repo(repo.clone())
    );
}

/// Starts a watch of `repo` that comes to nothing, and returns once its thread ended.
fn refused(
    app: &tauri::App<tauri::test::MockRuntime>,
    repo: &RepoPath,
    register: impl Registration,
) {
    start(app, repo, register).unwrap().join().unwrap();
}

/// A registration that returns `result` once the returned sender is sent to.
fn held(result: notify::Result<()>) -> (Sender<()>, impl Registration) {
    let (release, released) = mpsc::channel::<()>();

    (release, move |_: &mut RecommendedWatcher, _: &[PathBuf]| {
        let _ = released.recv_timeout(STALL);
        result
    })
}

fn failing(_: &mut RecommendedWatcher, _: &[PathBuf]) -> notify::Result<()> {
    Err(notify::Error::generic("registration failed"))
}

fn registering() -> impl Registration {
    |_: &mut RecommendedWatcher, _: &[PathBuf]| Ok(())
}

#[test]
fn an_enabled_start_records_the_path() {
    let app = app_with(WatcherState::default());
    let (_directory, repo) = repository();

    watched(&app, &repo);

    assert_eq!(recorded(&app), [repo]);
}

#[test]
fn stopping_one_path_leaves_the_other_registered() {
    let app = app_with(WatcherState::default());
    let (_one, repo_one) = repository();
    let (_two, repo_two) = repository();
    watched(&app, &repo_one);
    watched(&app, &repo_two);

    stop_watcher(&repo_one, &app.state::<WatcherState>());

    assert_eq!(recorded(&app), [repo_two]);
}

#[test]
fn stopping_a_path_ends_its_watch() {
    let app = app_with(WatcherState::default());
    let (_directory, repo) = repository();
    let reports = changed_reports(&app);
    let watching = start(&app, &repo, registering()).unwrap();
    reports.recv().unwrap();

    stop_watcher(&repo, &app.state::<WatcherState>());

    assert!(watching.join().is_ok());
}

#[test]
fn the_start_returns_before_the_registration_does() {
    let app = app_with(WatcherState::default());
    let (_directory, repo) = repository();
    let reports = changed_reports(&app);
    let (release, registration) = held(Ok(()));

    start(&app, &repo, registration).unwrap();
    let while_registering = recorded(&app);
    release.send(()).unwrap();
    reports.recv().unwrap();

    assert_eq!(while_registering, Vec::<RepoPath>::new());
    assert_eq!(recorded(&app), [repo]);
}

#[test]
fn a_disabled_state_skips_registration_and_records_nothing() {
    let app = app_with(WatcherState::disabled());
    let registration_called = Arc::new(AtomicBool::new(false));
    let called = Arc::clone(&registration_called);

    let watching = start(&app, &REPO, move |_, _| {
        called.store(true, Ordering::SeqCst);
        Ok(())
    });

    assert!(watching.is_none());
    assert!(!registration_called.load(Ordering::SeqCst));
    assert_eq!(recorded(&app), Vec::<RepoPath>::new());
}

#[test]
fn a_failed_registration_reports_the_repository_as_unwatched() {
    let app = app_with(WatcherState::default());
    let (_directory, repo) = repository();
    let reports = unwatched_reports(&app);

    refused(&app, &repo, failing);

    assert_eq!(*reports.lock().unwrap(), [WatchUnavailable { repo }]);
    assert_eq!(recorded(&app), Vec::<RepoPath>::new());
}

#[test]
fn a_repository_whose_git_directory_is_missing_is_reported_as_unwatched() {
    let app = app_with(WatcherState::default());
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join(".git"), "gitdir: gone\n").unwrap();
    let repo = RepoPath::from(directory.path().to_str().unwrap());
    let reports = unwatched_reports(&app);

    refused(&app, &repo, registering());

    assert_eq!(*reports.lock().unwrap(), [WatchUnavailable { repo }]);
}

mod when_the_repository_closes_during_the_start {
    use super::*;

    #[test]
    fn the_repository_is_never_watched() {
        let app = app_with(WatcherState::default());
        let (_directory, repo) = repository();
        let (release, registration) = held(Ok(()));
        let watching = start(&app, &repo, registration).unwrap();

        stop_watcher(&repo, &app.state::<WatcherState>());
        release.send(()).unwrap();
        watching.join().unwrap();

        assert_eq!(recorded(&app), Vec::<RepoPath>::new());
    }

    #[test]
    fn a_failed_registration_reports_nothing() {
        let app = app_with(WatcherState::default());
        let (_directory, repo) = repository();
        let reports = unwatched_reports(&app);
        let (release, registration) = held(Err(notify::Error::generic("registration failed")));
        let watching = start(&app, &repo, registration).unwrap();

        stop_watcher(&repo, &app.state::<WatcherState>());
        release.send(()).unwrap();
        watching.join().unwrap();

        assert_eq!(*reports.lock().unwrap(), Vec::<WatchUnavailable>::new());
    }
}

mod when_the_repository_opens_again_during_the_start {
    use super::*;

    #[test]
    fn the_earlier_start_neither_reports_nor_disturbs_the_later_watch() {
        let app = app_with(WatcherState::default());
        let (_directory, repo) = repository();
        let reports = unwatched_reports(&app);
        let (release, registration) = held(Err(notify::Error::generic("registration failed")));
        let earlier = start(&app, &repo, registration).unwrap();
        watched(&app, &repo);

        release.send(()).unwrap();
        earlier.join().unwrap();

        assert_eq!(*reports.lock().unwrap(), Vec::<WatchUnavailable>::new());
        assert_eq!(recorded(&app), [repo]);
    }
}
