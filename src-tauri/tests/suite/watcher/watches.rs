use std::path::Path;
use std::sync::mpsc;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use tauri::Listener;
use trunk_git::test_repo::DEADLINE;
use trunk_lib::headless;
use trunk_lib::headless::Headless;
use trunk_lib::repo_changed::RepoChanged;
use trunk_lib::repo_path::RepoPath;
use trunk_lib::watcher::{WatcherState, watch_in_background};

use crate::common::application::ApplicationHarness;
use crate::common::changed_files::files_in;

/// How long a test waits for a watch to go live. macOS registers the watch through
/// fseventsd, which takes tens of seconds while it is busy. It bounds a failure, never
/// a pass.
const WATCH_START_TIMEOUT: Duration = Duration::from_secs(90);

pub(super) fn watching() -> Headless {
    ApplicationHarness::setup()
        .with_watcher(WatcherState::default())
        .boot()
}

pub(super) fn named(path: &Path) -> RepoPath {
    path.to_str().unwrap().into()
}

/// Watch `path` and return once the watch is live, which it reports by publishing the
/// whole repository as changed. The watch starts past the test's setup writes, so they
/// never reach a report as changes made after it.
pub(super) fn watch_live(
    events: &Receiver<String>,
    path: &Path,
    handle: tauri::AppHandle<headless::Runtime>,
) {
    trunk_watch::settled::file_events_settled();
    let repo = named(path);
    watch_in_background(repo.clone(), handle).unwrap();
    let payload = events
        .recv_timeout(WATCH_START_TIMEOUT)
        .expect("the watch reports the whole repository once it is live");
    let emitted: RepoChanged = serde_json::from_str(&payload).unwrap();

    assert_eq!(emitted, RepoChanged::whole_repo(repo));
}

pub(super) fn repo_changed_events<R: tauri::Runtime>(
    handle: &tauri::AppHandle<R>,
) -> Receiver<String> {
    let (tx, rx) = mpsc::channel();
    handle.listen("repo-changed", move |event| {
        let _ = tx.send(event.payload().to_owned());
    });

    rx
}

#[expect(
    clippy::disallowed_methods,
    reason = "the wait bounds a failure over several events of a real watcher"
)]
pub(super) fn await_event_naming(events: &Receiver<String>, relative_path: &str) -> RepoChanged {
    let deadline = std::time::Instant::now() + DEADLINE;
    let mut seen: Vec<Vec<String>> = Vec::new();

    while let Some(remaining) = deadline.checked_duration_since(std::time::Instant::now()) {
        let Ok(payload) = events.recv_timeout(remaining) else {
            break;
        };

        let emitted: RepoChanged = serde_json::from_str(&payload).unwrap();

        if files_in(&emitted).iter().any(|path| path == relative_path) {
            return emitted;
        }

        seen.push(files_in(&emitted).to_vec());
    }

    panic!("no repo-changed event named {relative_path}; saw {seen:?}");
}

pub(super) fn deliver<const N: usize>(
    app: &tauri::App<headless::Runtime>,
    root: &Path,
    files: [&str; N],
) {
    tauri::async_runtime::block_on(WatcherState::disabled().deliver_changes(
        &named(root),
        files.map(|file| root.join(file)),
        app.handle(),
    ))
    .unwrap();
}
