//! Integration tests: Filesystem watcher with real notify events
//! Uses real filesystem events with generous timeouts, and uses `tauri::test::mock_app()` for `AppHandle` instances.

use crate::common::context::TestContext;
use std::path::Path;
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;
use tauri::{Listener, Manager};
use trunk_git::status::{Entries, dirty_status_options};
use trunk_lib::activity::ActivityState;
use trunk_lib::repo_path::RepoPath;
use trunk_lib::state::{
    CommitCache, GraphCache, GraphRebuild, OpenRepo, RefVisibilityState, RemoteOps, RunningOp,
};
use trunk_lib::watcher::{RepoChanged, WatcherState, watch_in_background};
use trunk_watch::changes::Paths;

/// How long a test waits for an event before calling it absent. Generous, since
/// it bounds a failure, never a pass.
const EVENT_TIMEOUT: Duration = Duration::from_secs(2);

/// How long a test waits for a watch to go live. macOS registers the watch through
/// fseventsd, which takes tens of seconds while it is busy. It bounds a failure, never
/// a pass.
const WATCH_START_TIMEOUT: Duration = Duration::from_secs(90);

fn watcher_app() -> tauri::App<tauri::test::MockRuntime> {
    let app = tauri::test::mock_app();
    app.manage(ActivityState::default());
    app.manage(CommitCache::new(GraphCache::default()));
    app.manage(RunningOp(Mutex::new(RemoteOps::default())));
    app.manage(RefVisibilityState::default());
    app.manage(WatcherState::default());
    app
}

/// What a window that opened the repository at `path` calls it.
fn named(path: &Path) -> RepoPath {
    path.to_str().unwrap().into()
}

/// Watch `path` and return once the watch is live, which it reports by publishing the
/// whole repository as changed. The watch starts past the test's setup writes, so they
/// never reach a report as changes made after it.
fn watch_live(
    events: &Receiver<String>,
    path: &Path,
    handle: tauri::AppHandle<tauri::test::MockRuntime>,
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

/// Listen for `repo-changed` on `handle`, returning the receiving half of a
/// channel the listener sends to. The test blocks on that channel, so the
/// event itself decides the outcome; the timeout only bounds a failure.
fn repo_changed_events<R: tauri::Runtime>(handle: &tauri::AppHandle<R>) -> Receiver<String> {
    let (tx, rx) = mpsc::channel();
    handle.listen("repo-changed", move |event| {
        let _ = tx.send(event.payload().to_owned());
    });

    rx
}

fn await_event_naming(events: &Receiver<String>, relative_path: &str) -> RepoChanged {
    let deadline = std::time::Instant::now() + EVENT_TIMEOUT;
    let mut seen: Vec<Vec<String>> = Vec::new();

    while let Some(remaining) = deadline.checked_duration_since(std::time::Instant::now()) {
        let Ok(payload) = events.recv_timeout(remaining) else {
            break;
        };
        let emitted: RepoChanged = serde_json::from_str(&payload).unwrap();

        if emitted.paths.iter().any(|path| path == relative_path) {
            return emitted;
        }

        seen.push(emitted.paths);
    }

    panic!("no repo-changed event named {relative_path}; saw {seen:?}");
}

#[test]
fn watcher_names_the_repository_for_rapid_nested_writes() {
    let app = watcher_app();
    let handle = app.handle().clone();
    let events = repo_changed_events(&handle);
    let dir = tempfile::tempdir().unwrap();
    git2::Repository::init(dir.path()).unwrap();
    let nested_dir = dir.path().join("nested");
    std::fs::create_dir(&nested_dir).unwrap();
    watch_live(&events, dir.path(), handle);

    for index in 0..5 {
        std::fs::write(
            nested_dir.join(format!("rapid-{index}.txt")),
            format!("content {index}"),
        )
        .unwrap();
    }
    let payload = events
        .recv_timeout(EVENT_TIMEOUT)
        .expect("repo-changed should fire once the debounce window closes");
    let emitted: RepoChanged = serde_json::from_str(&payload).unwrap();

    assert_eq!(emitted.repo, named(dir.path()));
}

/// The event carries what changed, so a subscriber showing one file can tell a
/// write to it from a write to anything else under the repository.
#[test]
fn watcher_names_the_written_file_relative_to_the_repository() {
    let app = watcher_app();
    let handle = app.handle().clone();
    let events = repo_changed_events(&handle);
    let dir = tempfile::tempdir().unwrap();
    git2::Repository::init(dir.path()).unwrap();
    let nested_dir = dir.path().join("nested");
    std::fs::create_dir(&nested_dir).unwrap();
    watch_live(&events, dir.path(), handle);

    std::fs::write(nested_dir.join("only.txt"), "content").unwrap();
    let emitted = await_event_naming(&events, "nested/only.txt");

    assert_eq!(emitted.repo, named(dir.path()));
}

/// A git directory kept inside the worktree, under a name the worktree ignores, is
/// still the repository's own state.
#[test]
fn a_moved_head_emits_a_repository_change_where_the_worktree_ignores_its_git_directory() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    git2::Repository::init_opts(
        root.join("meta"),
        git2::RepositoryInitOptions::new()
            .no_dotgit_dir(true)
            .workdir_path(&root),
    )
    .unwrap();
    std::fs::write(root.join(".gitignore"), "meta/\n").unwrap();
    let app = watcher_app();
    let events = repo_changed_events(app.handle());

    deliver(&app, &root, ["meta/HEAD"]);

    let emitted: RepoChanged = serde_json::from_str(&events.try_recv().unwrap()).unwrap();
    assert_eq!(emitted.paths, ["meta/HEAD"]);
}

#[test]
fn a_write_to_the_index_emits_a_repository_change_naming_it() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    git2::Repository::init(&root).unwrap();
    let app = watcher_app();
    let events = repo_changed_events(app.handle());

    deliver(&app, &root, [".git/index"]);

    let emitted: RepoChanged = serde_json::from_str(&events.try_recv().unwrap()).unwrap();
    assert_eq!(emitted.paths, [".git/index"]);
}

/// Read the graph of `path` into the app's cache.
fn capture_graph(app: &tauri::App<tauri::test::MockRuntime>, path: &Path) {
    let (cache, visibility) = (
        app.state::<CommitCache>(),
        app.state::<RefVisibilityState>(),
    );
    let repo = OpenRepo::new(path.to_path_buf());
    tauri::async_runtime::block_on(
        GraphRebuild::new(
            ActivityState::default().acquire().unwrap(),
            &cache,
            &visibility,
        )
        .rebuild(named(path), move || repo.read_graph()),
    )
    .unwrap();
}

/// Whether the cached graph of `path` no longer stands, so its next reader rebuilds it.
fn graph_was_invalidated(app: &tauri::App<tauri::test::MockRuntime>, path: &Path) -> bool {
    let (cache, visibility) = (
        app.state::<CommitCache>(),
        app.state::<RefVisibilityState>(),
    );
    tauri::async_runtime::block_on(
        GraphRebuild::new(
            ActivityState::default().acquire().unwrap(),
            &cache,
            &visibility,
        )
        .reconcile_refs(named(path), OpenRepo::new(path.to_path_buf())),
    )
    .unwrap()
    .is_some()
}

/// Hand the watcher `files` of the repository at `root` as changed.
fn deliver<const N: usize>(
    app: &tauri::App<tauri::test::MockRuntime>,
    root: &Path,
    files: [&str; N],
) {
    tauri::async_runtime::block_on(WatcherState::disabled().deliver_changes(
        &named(root),
        Paths::of(files.map(|file| root.join(file))).unwrap(),
        app.handle(),
    ))
    .unwrap();
}

/// A repository with an untracked file that its rules ignore.
fn repo_with_an_ignored_artifact() -> TestContext {
    let context = TestContext::builder()
        .with_file("tracked.txt", "tracked")
        .with_commit("initial")
        .build();
    std::fs::write(context.repo_path().join(".gitignore"), "artifacts/\n").unwrap();
    std::fs::create_dir(context.repo_path().join("artifacts")).unwrap();
    std::fs::write(context.repo_path().join("artifacts/probe.txt"), "ignored").unwrap();
    context
}

#[test]
fn ignored_untracked_writes_emit_no_repository_change() {
    let context = repo_with_an_ignored_artifact();
    let app = watcher_app();
    let events = repo_changed_events(app.handle());
    capture_graph(&app, context.repo_path());

    deliver(&app, context.repo_path(), ["artifacts/probe.txt"]);

    assert_eq!(events.try_iter().count(), 0);
    assert!(!graph_was_invalidated(&app, context.repo_path()));
}

#[test]
fn an_unreadable_index_reports_ignored_writes_and_invalidates_the_capture() {
    let context = repo_with_an_ignored_artifact();
    let app = watcher_app();
    let events = repo_changed_events(app.handle());
    capture_graph(&app, context.repo_path());
    let index = context.repo().path().join("index");
    let readable = std::fs::read(&index).unwrap();
    std::fs::write(&index, "unreadable index").unwrap();

    deliver(&app, context.repo_path(), ["artifacts/probe.txt"]);

    std::fs::write(index, readable).unwrap();
    let emitted: RepoChanged = serde_json::from_str(&events.try_recv().unwrap()).unwrap();
    assert_eq!(emitted.paths, ["artifacts/probe.txt"]);
    assert!(graph_was_invalidated(&app, context.repo_path()));
}

#[test]
fn ignored_batch_preserves_tracked_paths_and_directory_notifications() {
    let context = TestContext::builder()
        .with_file("artifacts/tracked.txt", "tracked")
        .with_commit("initial")
        .build();
    let repo = context.repo();
    std::fs::write(context.repo_path().join(".gitignore"), "artifacts/\n").unwrap();
    std::fs::write(
        context.repo_path().join("artifacts/untracked.txt"),
        "ignored",
    )
    .unwrap();
    assert!(repo.is_path_ignored("artifacts/tracked.txt").unwrap());
    let app = watcher_app();
    let events = repo_changed_events(app.handle());

    deliver(
        &app,
        context.repo_path(),
        [
            "artifacts/tracked.txt",
            "artifacts/untracked.txt",
            "artifacts",
        ],
    );

    let emitted: RepoChanged = serde_json::from_str(&events.try_recv().unwrap()).unwrap();
    assert_eq!(emitted.paths, ["artifacts", "artifacts/tracked.txt"]);
}

#[test]
fn ignored_conflict_paths_and_ignore_rules_remain_observable() {
    let context = TestContext::builder()
        .with_file("artifacts/conflict.txt", "tracked")
        .with_commit("initial")
        .build();
    let repo = context.repo();
    let mut index = repo.index().unwrap();
    let mut conflicted = index
        .get_path(Path::new("artifacts/conflict.txt"), 0)
        .unwrap();
    index
        .remove_path(Path::new("artifacts/conflict.txt"))
        .unwrap();
    conflicted.flags |= 1 << 12;
    index.add(&conflicted).unwrap();
    index.write().unwrap();
    std::fs::write(context.repo_path().join(".gitignore"), "artifacts/\n").unwrap();
    std::fs::write(context.repo_path().join("artifacts/.gitignore"), "*.log\n").unwrap();
    let app = watcher_app();
    let events = repo_changed_events(app.handle());

    deliver(
        &app,
        context.repo_path(),
        ["artifacts/conflict.txt", "artifacts/.gitignore"],
    );

    let emitted: RepoChanged = serde_json::from_str(&events.try_recv().unwrap()).unwrap();
    assert_eq!(
        emitted.paths,
        ["artifacts/.gitignore", "artifacts/conflict.txt"]
    );
}

#[test]
fn ignored_submodule_children_still_report_parent_dirtiness() {
    let child = TestContext::builder()
        .with_file("src/a.rs", "original")
        .with_commit("initial")
        .build();
    let parent = TestContext::new_empty();
    let repo = parent.repo();
    let mut submodule = repo
        .submodule(child.path().as_str(), Path::new("vendor/lib"), true)
        .unwrap();
    let nested = submodule.clone(None).unwrap();
    submodule.add_finalize().unwrap();
    let mut index = repo.index().unwrap();
    let tree_id = index.write_tree().unwrap();
    let tree = repo.find_tree(tree_id).unwrap();
    let signature = git2::Signature::new(
        "Fixture",
        "fixture@example.invalid",
        &git2::Time::new(1000, 0),
    )
    .unwrap();
    repo.commit(
        Some("HEAD"),
        &signature,
        &signature,
        "submodule",
        &tree,
        &[],
    )
    .unwrap();
    std::fs::write(parent.repo_path().join(".gitignore"), "vendor/\n").unwrap();
    std::fs::write(nested.workdir().unwrap().join("src/a.rs"), "modified").unwrap();
    let entries = Entries::read(&repo, &mut dirty_status_options()).unwrap();
    assert!(
        entries
            .iter()
            .any(|entry| entry.path_bytes() == b"vendor/lib"
                && entry.status().contains(git2::Status::WT_MODIFIED))
    );
    assert!(repo.is_path_ignored("vendor/lib/src/a.rs").unwrap());
    let app = watcher_app();
    let events = repo_changed_events(app.handle());

    deliver(&app, parent.repo_path(), ["vendor/lib/src/a.rs"]);

    let emitted: RepoChanged = serde_json::from_str(&events.try_recv().unwrap()).unwrap();
    assert_eq!(emitted.paths, ["vendor/lib/src/a.rs"]);
}
