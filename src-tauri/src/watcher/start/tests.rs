mod registrations;
mod watched_app;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::*;
use crate::repo_changed::tests::reports::reported_changes;
use crate::repo_path::fixture::REPO;
use registrations::{failing, held, registering};
use watched_app::{app_with, recorded, refused, repository, start, unwatched_reports, watched};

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
    let reports = reported_changes(&app);
    let watching = start(&app, &repo, registering()).unwrap();
    reports.recv().unwrap();

    stop_watcher(&repo, &app.state::<WatcherState>());

    assert!(watching.join().is_ok());
}

#[test]
fn the_start_returns_before_the_registration_does() {
    let app = app_with(WatcherState::default());
    let (_directory, repo) = repository();
    let reports = reported_changes(&app);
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
