use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use trunk_watch::writers::Writer;

use super::*;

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
    let app = tauri::test::mock_app();
    app.manage(state);
    app
}

fn recorded(app: &tauri::App<tauri::test::MockRuntime>) -> Vec<String> {
    let mut repos: Vec<String> = app
        .state::<WatcherState>()
        .watches
        .lock()
        .unwrap()
        .live
        .keys()
        .cloned()
        .collect();

    repos.sort();
    repos
}

fn unwatched_reports(
    app: &tauri::App<tauri::test::MockRuntime>,
) -> Arc<Mutex<Vec<WatchUnavailable>>> {
    let reports = Arc::new(Mutex::new(Vec::new()));
    let reported = Arc::clone(&reports);
    tauri::Listener::listen(app.handle(), WATCH_UNAVAILABLE, move |event| {
        reported
            .lock()
            .unwrap()
            .push(serde_json::from_str(event.payload()).unwrap());
    });

    reports
}

fn start(
    app: &tauri::App<tauri::test::MockRuntime>,
    repo: &str,
    register: impl Registration,
) -> Option<std::thread::JoinHandle<()>> {
    watch_in_background_with_registration(PathBuf::from(repo), app.handle().clone(), register)
        .unwrap()
}

fn started(app: &tauri::App<tauri::test::MockRuntime>, repo: &str, register: impl Registration) {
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

    started(&app, "repo", registering());

    assert_eq!(recorded(&app), ["repo"]);
}

#[test]
fn stopping_one_path_leaves_the_other_registered() {
    let app = app_with(WatcherState::default());
    started(&app, "repo-one", registering());
    started(&app, "repo-two", registering());

    stop_watcher("repo-one", &app.state::<WatcherState>());

    assert_eq!(recorded(&app), ["repo-two"]);
}

#[test]
fn the_start_returns_before_the_registration_does() {
    let app = app_with(WatcherState::default());
    let (release, registration) = held(Ok(()));

    let watching = start(&app, "repo", registration).unwrap();
    let while_registering = recorded(&app);
    release.send(()).unwrap();
    watching.join().unwrap();

    assert_eq!(while_registering, Vec::<String>::new());
    assert_eq!(recorded(&app), ["repo"]);
}

#[test]
fn a_linked_worktree_registers_its_shared_git_directory_with_it_in_one_registration() {
    let directory = tempfile::tempdir().unwrap();
    let repo = git2::Repository::init(directory.path().join("primary")).unwrap();
    let signature = git2::Signature::now("Fixture", "fixture@example.com").unwrap();
    let tree_id = repo.treebuilder(None).unwrap().write().unwrap();
    let tree = repo.find_tree(tree_id).unwrap();
    let commit_id = repo
        .commit(Some("HEAD"), &signature, &signature, "initial", &tree, &[])
        .unwrap();
    let commit = repo.find_commit(commit_id).unwrap();
    repo.branch("linked", &commit, false).unwrap();
    let branch = repo.find_reference("refs/heads/linked").unwrap();
    let mut options = git2::WorktreeAddOptions::new();
    options.reference(Some(&branch));
    let linked = directory.path().join("linked");
    repo.worktree("linked", &linked, Some(&options)).unwrap();
    let app = app_with(WatcherState::default());
    let registrations = Arc::new(Mutex::new(Vec::new()));
    let registered = Arc::clone(&registrations);

    started(&app, &linked.to_string_lossy(), move |_, paths| {
        registered.lock().unwrap().push(paths.to_vec());
        Ok(())
    });

    assert_eq!(
        *registrations.lock().unwrap(),
        [vec![
            linked,
            directory
                .path()
                .join("primary/.git")
                .canonicalize()
                .unwrap()
        ]]
    );
}

#[test]
fn a_disabled_state_skips_registration_and_records_nothing() {
    let app = app_with(WatcherState::disabled());
    let registration_called = Arc::new(AtomicBool::new(false));
    let called = Arc::clone(&registration_called);

    let watching = start(&app, "repo", move |_, _| {
        called.store(true, Ordering::SeqCst);
        Ok(())
    });

    assert!(watching.is_none());
    assert!(!registration_called.load(Ordering::SeqCst));
    assert_eq!(recorded(&app), Vec::<String>::new());
}

#[test]
fn a_failed_registration_reports_the_repository_as_unwatched() {
    let app = app_with(WatcherState::default());
    let reports = unwatched_reports(&app);

    started(&app, "repo", failing);

    assert_eq!(
        *reports.lock().unwrap(),
        [WatchUnavailable {
            repo: "repo".to_owned()
        }]
    );
    assert_eq!(recorded(&app), Vec::<String>::new());
}

mod when_the_repository_closes_during_the_start {
    use super::*;

    #[test]
    fn the_repository_is_never_watched() {
        let app = app_with(WatcherState::default());
        let (release, registration) = held(Ok(()));
        let watching = start(&app, "repo", registration).unwrap();

        stop_watcher("repo", &app.state::<WatcherState>());
        release.send(()).unwrap();
        watching.join().unwrap();

        assert_eq!(recorded(&app), Vec::<String>::new());
    }

    #[test]
    fn a_failed_registration_reports_nothing() {
        let app = app_with(WatcherState::default());
        let reports = unwatched_reports(&app);
        let (release, registration) = held(Err(notify::Error::generic("registration failed")));
        let watching = start(&app, "repo", registration).unwrap();

        stop_watcher("repo", &app.state::<WatcherState>());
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
        let reports = unwatched_reports(&app);
        let (release, registration) = held(Err(notify::Error::generic("registration failed")));
        let earlier = start(&app, "repo", registration).unwrap();
        started(&app, "repo", registering());

        release.send(()).unwrap();
        earlier.join().unwrap();

        assert_eq!(*reports.lock().unwrap(), Vec::<WatchUnavailable>::new());
        assert_eq!(recorded(&app), ["repo"]);
    }
}

#[test]
fn a_watch_sees_trunk_midway_through_writing_the_repository() {
    let directory = tempfile::tempdir().unwrap();
    let repo = git2::Repository::init(directory.path()).unwrap();
    let (_, writers) = open_for_watching(directory.path()).unwrap();

    let _turn = trunk_git::write_gate::wait_for_turn(&repo);

    assert_eq!(writers.current(), Writer::App);
}
