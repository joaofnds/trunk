use notify::{RecommendedWatcher, Watcher};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tokio::sync::oneshot;
use trunk_git::error::TrunkError;
use trunk_watch::changes::Changes;
use trunk_watch::git_dirs::{GitDirs, PathKind};
use trunk_watch::ignores::Ignores;
use trunk_watch::pacer::Pacer;
use trunk_watch::registration;
use trunk_watch::roots::{root_forms, watched_paths};
use trunk_watch::writers::{Writer, Writers};

/// The `repo-changed` payload.
///
/// `paths` names the files the change touched, relative to the repository root
/// and sorted, so a subscriber can tell whether a write concerns what it is
/// showing. An empty `paths` means the writer could not say, and every
/// subscriber refreshes: that is what the command sites emit, since a commit or
/// a checkout changes more than any list they could give (TRUNK-232).
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct RepoChanged {
    pub repo: String,
    pub paths: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graph_revision: Option<u64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub refs_only: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub command_completed: bool,
}

impl RepoChanged {
    /// A change whose extent is unknown, so every subscriber refreshes.
    #[must_use]
    pub fn whole_repo(repo: impl Into<String>) -> Self {
        Self {
            repo: repo.into(),
            paths: Vec::new(),
            graph_revision: None,
            refs_only: false,
            command_completed: false,
        }
    }

    /// A finished command requests immediate reads and advertises only a checked graph.
    #[must_use]
    pub fn completed(repo: impl Into<String>, cache: &crate::state::CommitCache) -> Self {
        let repo = repo.into();
        let graph_revision = cache.checked_revision(&repo);
        Self {
            graph_revision,
            command_completed: true,
            ..Self::whole_repo(repo)
        }
    }

    #[must_use]
    pub fn reconciled(repo: impl Into<String>, graph: &crate::state::ReconciledGraph) -> Self {
        Self {
            repo: repo.into(),
            paths: Vec::new(),
            graph_revision: Some(graph.revision),
            refs_only: !graph.worktree_context_changed,
            command_completed: false,
        }
    }

    /// A change confined to `changed`. A path outside `repo`, or one that cannot
    /// be made relative to it, leaves the payload unscoped rather than naming a
    /// file no subscriber can match.
    ///
    /// `roots` are the forms of the repository root a reported path may carry.
    /// The watcher passes the watched path and its canonical form, because
    /// `notify` reports through resolved symlinks: on macOS a repository under
    /// `/var/...` is reported under `/private/var/...`, and stripping only the
    /// watched path would leave every event unscoped (TRUNK-232).
    #[must_use]
    pub fn scoped_to(repo: &Path, roots: &[PathBuf], changed: &[PathBuf]) -> Self {
        let repo_string = repo.to_string_lossy().to_string();
        let mut paths = Vec::with_capacity(changed.len());

        for path in changed {
            let Some(relative) = roots.iter().find_map(|root| path.strip_prefix(root).ok()) else {
                return Self::whole_repo(repo_string);
            };

            // The root stripped against itself, so the report names the whole
            // repository rather than a file in it.
            if relative.as_os_str().is_empty() {
                return Self::whole_repo(repo_string);
            }

            paths.push(relative.to_string_lossy().replace('\\', "/"));
        }

        paths.sort_unstable();
        paths.dedup();

        Self {
            repo: repo_string,
            paths,
            graph_revision: None,
            refs_only: false,
            command_completed: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RefRefresh {
    Running,
    Pending,
}

/// Marks the cached graph unchecked, then tells subscribers the working tree changed.
/// # Errors
/// Returns the emit failure. The cache is already marked unchecked by then.
pub fn publish_worktree_change<R: Runtime>(
    app: &AppHandle<R>,
    change: RepoChanged,
) -> tauri::Result<()> {
    app.state::<crate::state::CommitCache>()
        .invalidate(&change.repo);
    app.emit("repo-changed", change)
}

/// What routing a batch did.
enum Routed {
    /// Nothing in the batch concerned a subscriber.
    Nothing,
    /// Subscribers were told, or will be once the ref reconciliation this
    /// holds, or one already running, ends.
    Published(Option<tauri::async_runtime::JoinHandle<()>>),
}

#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn route_changes<R: Runtime>(
    watched: &Path,
    roots: &[PathBuf],
    git: Option<&GitDirs>,
    changed: Changes,
    ignores: &mut Ignores,
    app: &AppHandle<R>,
    pending: &Arc<Mutex<HashMap<String, RefRefresh>>>,
) -> Routed {
    let Ok(activity) = crate::activity::Activity::for_app(app) else {
        return Routed::Nothing;
    };
    let Changes::Paths(changed) = changed else {
        let _ = publish_worktree_change(app, RepoChanged::whole_repo(watched.to_string_lossy()));
        return Routed::Published(None);
    };

    let mut relevant = Vec::new();
    let mut worktree = false;
    let ignores = ignores.view().ok();

    for path in changed {
        match git.map_or(PathKind::Worktree, |git| git.classify(&path)) {
            PathKind::Bookkeeping => {}
            PathKind::Worktree
                if ignores
                    .as_ref()
                    .is_some_and(|ignores| ignores.ignores(&path)) => {}
            PathKind::Refs => relevant.push(path),
            PathKind::Index | PathKind::GitState | PathKind::Worktree => {
                worktree = true;
                relevant.push(path);
            }
        }
    }
    if relevant.is_empty() && !worktree {
        return Routed::Nothing;
    }
    if worktree {
        let _ = publish_worktree_change(app, RepoChanged::scoped_to(watched, roots, &relevant));
        return Routed::Published(None);
    }
    let repo = watched.to_string_lossy().to_string();
    {
        let mut pending = pending.lock().unwrap();
        if let Some(refresh) = pending.get_mut(&repo) {
            *refresh = RefRefresh::Pending;
            return Routed::Published(None);
        }
        pending.insert(repo.clone(), RefRefresh::Running);
    }
    let common = git.map(|git| git.common().to_string_lossy().to_string());
    let pending = Arc::clone(pending);
    let app = app.clone();
    Routed::Published(Some(tauri::async_runtime::spawn(async move {
        loop {
            let running = app.state::<crate::state::RunningOp>();
            let _reconciliation = match &common {
                Some(common) => {
                    Some(crate::remote_ops::wait_background_idle(&running.0, common).await)
                }
                None => None,
            };
            pending
                .lock()
                .unwrap()
                .insert(repo.clone(), RefRefresh::Running);
            let cache = app.state::<crate::state::CommitCache>();
            let visibility = app.state::<crate::state::RefVisibilityState>();
            let reconciled = match app.state::<crate::state::RepoState>().repository(&repo) {
                Some(repository) => {
                    crate::state::GraphRebuild::new(activity.clone(), &cache, &visibility)
                        .reconcile_refs(repo.clone(), repository)
                        .await
                }
                None => Err(TrunkError::new("not_open", "Repository closed")),
            };
            match reconciled {
                Ok(Some(graph)) => {
                    let _ = app.emit(
                        "repo-changed",
                        RepoChanged::reconciled(repo.clone(), &graph),
                    );
                }
                Ok(None) => {}
                Err(error) if error.code == "not_open" => {}
                Err(_) => {
                    let _ = app.emit("repo-changed", RepoChanged::whole_repo(repo.clone()));
                }
            }
            let mut pending = pending.lock().unwrap();
            if pending.get(&repo) != Some(&RefRefresh::Pending) {
                pending.remove(&repo);
                drop(pending);
                break;
            }
        }
    })))
}

/// Upper bound on how long pull waits for a busy watcher before refreshing on its own.
const COVER_PENDING_TIMEOUT: Duration = Duration::from_millis(50);

/// The git directories of the worktree at `path`, and where to look for a writer
/// midway through it, read from one open of the repository.
fn open_for_watching(path: &Path) -> Option<(GitDirs, Writers)> {
    let repo = git2::Repository::open(path).ok()?;
    let git = GitDirs::of(&repo).ok()?;
    let writers = Writers::of(&repo);
    Some((git, writers))
}

enum Message {
    Changes(Changes),
    CatchUp,
    CoverPending(oneshot::Sender<bool>),
    Stop,
}

/// A full refresh can cover changes already queued by this watch. If the refresh
/// fails or is cancelled, ask the same watch to report the repository as changed.
pub(crate) struct WatchRefresh {
    outbox: Sender<Message>,
    restore_on_drop: bool,
}

impl WatchRefresh {
    async fn request(outbox: Sender<Message>) -> Option<Self> {
        let (covered, receipt) = oneshot::channel();
        outbox.send(Message::CoverPending(covered)).ok()?;
        let mut refresh = Self {
            outbox,
            restore_on_drop: true,
        };
        // An acknowledgement can cross the timeout. Keep the fallback armed until the
        // full refresh succeeds if the caller cannot tell whether the batch was covered.
        if let Ok(receipt) = tokio::time::timeout(COVER_PENDING_TIMEOUT, receipt).await {
            refresh.restore_on_drop = receipt.unwrap_or(false);
        }
        Some(refresh)
    }

    pub(crate) fn complete(mut self) {
        self.restore_on_drop = false;
    }
}

impl Drop for WatchRefresh {
    fn drop(&mut self) {
        if self.restore_on_drop {
            drop(self.outbox.send(Message::CatchUp));
        }
    }
}

/// A value that drops on a thread of its own, so dropping its owner returns at once.
struct DetachedDrop<T: Send + 'static>(Option<T>);

impl<T: Send + 'static> DetachedDrop<T> {
    const fn new(value: T) -> Self {
        Self(Some(value))
    }
}

impl<T: Send + 'static> Drop for DetachedDrop<T> {
    fn drop(&mut self) {
        let value = self.0.take();
        drop(
            std::thread::Builder::new()
                .name("trunk detached drop".to_string())
                .spawn(move || drop(value)),
        );
    }
}

impl<T: Send + 'static> std::ops::Deref for DetachedDrop<T> {
    type Target = T;

    fn deref(&self) -> &T {
        self.0
            .as_ref()
            .expect("the value is present until the drop")
    }
}

impl<T: Send + 'static> std::ops::DerefMut for DetachedDrop<T> {
    fn deref_mut(&mut self) -> &mut T {
        self.0
            .as_mut()
            .expect("the value is present until the drop")
    }
}

/// A repository's filesystem watch and the thread that paces what it reports.
///
/// Dropping it stops the pacer before it returns. The watch stops on a thread of its
/// own, because notify's macOS watcher waits on fseventsd to unregister its stream,
/// which takes tens of seconds while fseventsd is busy.
pub struct RepoWatcher {
    watcher: DetachedDrop<RecommendedWatcher>,
    outbox: Sender<Message>,
}

impl RepoWatcher {
    /// `deliver` makes, on the watcher's own thread, what routes a released batch and
    /// answers whether it refreshed a subscriber. `writers` tells who is midway through
    /// writing the repository, and without them a batch never waits for a writer.
    fn start<D>(
        writers: Option<Writers>,
        deliver: impl FnOnce() -> D + Send + 'static,
    ) -> notify::Result<Self>
    where
        D: FnMut(Changes) -> bool,
    {
        let (outbox, inbox) = mpsc::channel();

        std::thread::Builder::new()
            .name("trunk repo watcher".to_string())
            .spawn(move || pace(&inbox, writers.as_ref(), deliver()))?;

        let forward = outbox.clone();
        let watcher = RecommendedWatcher::new(
            move |event| forward_changes(&forward, event),
            registration::config(),
        )?;

        Ok(Self {
            watcher: DetachedDrop::new(watcher),
            outbox,
        })
    }

    /// Report the whole repository as changed, for what changed before the watch began.
    fn catch_up(&self) {
        drop(self.outbox.send(Message::CatchUp));
    }
}

impl Drop for RepoWatcher {
    fn drop(&mut self) {
        drop(self.outbox.send(Message::Stop));
    }
}

/// Hands what `event` changed to the pacer, and nothing for an event that changed nothing.
fn forward_changes(pacer: &Sender<Message>, event: notify::Result<notify::Event>) {
    if let Some(changes) = Changes::of(event) {
        drop(pacer.send(Message::Changes(changes)));
    }
}

fn pace(
    inbox: &Receiver<Message>,
    writers: Option<&Writers>,
    mut deliver: impl FnMut(Changes) -> bool,
) {
    let started = Instant::now();
    let mut pacer = Pacer::default();

    loop {
        let message = pacer.deadline().map_or_else(
            || inbox.recv().map_err(RecvTimeoutError::from),
            |deadline| inbox.recv_timeout(deadline.saturating_sub(started.elapsed())),
        );

        match message {
            Ok(Message::Changes(changes)) => pacer.record(started.elapsed(), changes),
            Ok(Message::CatchUp) => pacer.record(started.elapsed(), Changes::Unscoped),
            Ok(Message::CoverPending(covered)) => {
                if covered.send(pacer.holds()).is_ok() {
                    pacer.discard();
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => return,
        }

        pacer.release(
            started.elapsed(),
            || writers.map_or(Writer::Nobody, Writers::current),
            &mut deliver,
        );
    }
}

/// The repositories being watched, and the watch starts not yet finished.
#[derive(Default)]
pub struct Watches {
    live: HashMap<String, RepoWatcher>,
    starting: HashMap<String, u64>,
    started: u64,
}

impl Watches {
    /// How many repositories have a live watch.
    #[cfg(feature = "test-util")]
    #[must_use]
    pub fn live_count(&self) -> usize {
        self.live.len()
    }

    fn begin(&mut self, repo: String) -> u64 {
        self.started += 1;
        self.starting.insert(repo, self.started);

        self.started
    }

    /// Whether `start` is still the start of `repo` that a watch may finish, which
    /// it stops being once the repository is closed or opened again.
    fn finish(&mut self, repo: &str, start: u64) -> bool {
        let current = self.starting.get(repo) == Some(&start);

        if current {
            self.starting.remove(repo);
        }

        current
    }

    fn stop(&mut self, repo: &str) {
        self.starting.remove(repo);
        self.live.remove(repo);
    }
}

pub struct WatcherState {
    pub watches: Mutex<Watches>,
    pub enabled: bool,
    pending_refs: Arc<Mutex<HashMap<String, RefRefresh>>>,
}

impl Default for WatcherState {
    fn default() -> Self {
        Self {
            watches: Mutex::default(),
            enabled: true,
            pending_refs: Arc::default(),
        }
    }
}

impl WatcherState {
    /// Cover queued changes before reading the refreshed graph. Borrow the write
    /// turn so the batch stays held until the watcher acknowledges the request.
    pub(crate) async fn cover_pending(
        &self,
        repo: &str,
        session: u64,
        cache: &crate::state::CommitCache,
        _turn: &trunk_git::write_gate::Turn,
    ) -> Option<WatchRefresh> {
        let outbox = self.watches.lock().unwrap().live.get(repo)?.outbox.clone();
        if cache.session_id(repo) != Some(session) {
            return None;
        }
        WatchRefresh::request(outbox).await
    }

    /// A state that refuses to watch. The application test harness manages one of
    /// these, so `open_repo` runs unchanged while no filesystem watch is created.
    #[must_use]
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            ..Default::default()
        }
    }

    /// Deliver an observed batch and join its ref reconciliation without waiting on the pacer.
    /// # Errors
    /// Returns `spawn_error` if the reconciliation task fails to join.
    #[cfg(feature = "test-util")]
    pub async fn deliver_changes<R: Runtime>(
        &self,
        path: &Path,
        changed: trunk_watch::changes::Paths,
        app: &AppHandle<R>,
    ) -> Result<(), TrunkError> {
        let git = open_for_watching(path).map(|(git, _)| git);
        let routed = route_changes(
            path,
            &root_forms(path),
            git.as_ref(),
            Changes::Paths(changed),
            &mut Ignores::of(path),
            app,
            &self.pending_refs,
        );

        if let Routed::Published(Some(task)) = routed {
            task.await
                .map_err(|error| TrunkError::new("spawn_error", error.to_string()))?;
        }

        Ok(())
    }
}

/// The event that tells the frontend a repository is open but unwatched.
pub const WATCH_UNAVAILABLE: &str = "watch-unavailable";

/// The `watch-unavailable` payload.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WatchUnavailable {
    pub repo: String,
}

/// Watch `path` from a thread of its own.
///
/// The caller never waits on the platform registering the watch, which on macOS
/// waits on fseventsd and can take tens of seconds. A `stop_watcher` after this call
/// cancels the start, so call it under the lock that registers the repository as open,
/// which `close_repo` holds while it stops the watch. Once recorded, the watch reports
/// the whole repository as changed, since nothing changed before it began is reported.
/// A watch that cannot register emits `watch-unavailable`.
///
/// # Errors
///
/// Returns the error from spawning the thread, after which nothing is watched.
///
/// # Panics
///
/// Panics when the watcher lock is poisoned.
pub fn watch_in_background<R: Runtime>(path: PathBuf, app: AppHandle<R>) -> std::io::Result<()> {
    watch_in_background_with_registration(path, app, registration::register).map(drop)
}

fn watch_in_background_with_registration<R, F>(
    path: PathBuf,
    app: AppHandle<R>,
    register: F,
) -> std::io::Result<Option<std::thread::JoinHandle<()>>>
where
    R: Runtime,
    F: FnOnce(&mut RecommendedWatcher, &[PathBuf]) -> notify::Result<()> + Send + 'static,
{
    let state = app.state::<WatcherState>();
    if !state.enabled {
        return Ok(None);
    }

    let repo = path.to_string_lossy().to_string();
    let start = state.watches.lock().unwrap().begin(repo.clone());
    let watching = app.clone();
    let started = std::thread::Builder::new()
        .name("trunk watch start".to_string())
        .spawn(move || finish_watch(&path, &watching, start, register));

    if started.is_err() {
        state.watches.lock().unwrap().finish(&repo, start);
    }
    started.map(Some)
}

/// Register the watch on `path` and record it, unless its start `start` was cancelled.
fn finish_watch<R, F>(path: &Path, app: &AppHandle<R>, start: u64, register: F)
where
    R: Runtime,
    F: FnOnce(&mut RecommendedWatcher, &[PathBuf]) -> notify::Result<()>,
{
    let state = app.state::<WatcherState>();
    let repo = path.to_string_lossy().to_string();
    let registered = watch_repository(path, app.clone(), &state, register);
    let mut watches = state.watches.lock().unwrap();
    if !watches.finish(&repo, start) {
        return;
    }

    match registered {
        Ok(repo_watcher) => {
            repo_watcher.catch_up();
            watches.live.insert(repo, repo_watcher);
        }
        Err(error) => {
            drop(watches);
            eprintln!("{repo} is not watched: {}", error.message);
            let _ = app.emit(WATCH_UNAVAILABLE, WatchUnavailable { repo });
        }
    }
}

/// A started watch on `path` and, where they lie outside it, its Git directories.
fn watch_repository<R, F>(
    path: &Path,
    app: AppHandle<R>,
    state: &WatcherState,
    register: F,
) -> Result<RepoWatcher, TrunkError>
where
    R: Runtime,
    F: FnOnce(&mut RecommendedWatcher, &[PathBuf]) -> notify::Result<()>,
{
    let watched = path.to_path_buf();
    let roots = root_forms(path);
    let (git, writers) = open_for_watching(path).unzip();
    let paths = match &git {
        Some(git) => watched_paths(path, git).map_err(|error| {
            TrunkError::new(
                "watcher_unavailable",
                format!("Repository could not be watched: {error}"),
            )
        })?,
        None => vec![path.to_path_buf()],
    };
    let pending = Arc::clone(&state.pending_refs);

    let mut repo_watcher = RepoWatcher::start(writers, move || {
        let mut ignores = Ignores::of(&watched);
        move |changed| match route_changes(
            &watched,
            &roots,
            git.as_ref(),
            changed,
            &mut ignores,
            &app,
            &pending,
        ) {
            Routed::Nothing => false,
            // The reconciliation runs detached; the next batch must not wait on it.
            Routed::Published(reconcile) => {
                drop(reconcile);
                true
            }
        }
    })
    .map_err(|_| TrunkError::new("watcher_unavailable", "Repository watcher could not start"))?;

    register(&mut repo_watcher.watcher, &paths).map_err(|error| {
        TrunkError::new(
            "watcher_unavailable",
            format!("Repository could not be watched: {error}"),
        )
    })?;
    Ok(repo_watcher)
}

/// Stop watching `path`, or cancel its watch's start. A path with no watch is not an error.
///
/// # Panics
///
/// Panics when the watcher lock is poisoned.
pub fn stop_watcher(path: &str, state: &WatcherState) {
    state.watches.lock().unwrap().stop(path);
}

#[cfg(test)]
mod tests {
    use super::*;
    use trunk_watch::changes::Paths;

    #[test]
    fn a_watch_sees_trunk_midway_through_writing_the_repository() {
        let directory = tempfile::tempdir().unwrap();
        let repo = git2::Repository::init(directory.path()).unwrap();
        let (_, writers) = open_for_watching(directory.path()).unwrap();

        let _turn = trunk_git::write_gate::wait_for_turn(&repo);

        assert_eq!(writers.current(), Writer::App);
    }

    #[test]
    fn a_read_reaches_no_pacer() {
        let (pacer, inbox) = mpsc::channel();
        let read = notify::Event::new(notify::EventKind::Access(notify::event::AccessKind::Read))
            .add_path("/repo/a".into());

        forward_changes(&pacer, Ok(read));

        assert!(inbox.try_recv().is_err());
    }

    #[test]
    fn gits_bookkeeping_emits_no_repository_change() {
        let app = tauri::test::mock_builder()
            .manage(crate::activity::ActivityState::default())
            .manage(crate::state::CommitCache::new(
                crate::state::GraphCache::default(),
            ))
            .manage(crate::state::RunningOp(Mutex::new(
                crate::state::RemoteOps::default(),
            )))
            .manage(crate::state::RefVisibilityState::default())
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let events = Arc::new(Mutex::new(Vec::new()));
        let observed = Arc::clone(&events);
        tauri::Listener::listen(app.handle(), "repo-changed", move |event| {
            observed.lock().unwrap().push(event.payload().to_owned());
        });
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let git = GitDirs::of(&git2::Repository::init(&root).unwrap()).unwrap();
        let bookkeeping = Paths::of(
            [
                "FETCH_HEAD",
                "ORIG_HEAD",
                "objects/aa/pack",
                "logs/refs/remotes/origin/main",
                "refs/remotes/origin/main.lock",
                "worktrees/other/index",
            ]
            .map(|path| git.common().join(path)),
        )
        .unwrap();

        let routed = route_changes(
            &root,
            std::slice::from_ref(&root),
            Some(&git),
            Changes::Paths(bookkeeping),
            &mut Ignores::of(&root),
            app.handle(),
            &Arc::default(),
        );

        assert!(matches!(routed, Routed::Nothing));
        assert!(events.lock().unwrap().is_empty());
    }

    #[test]
    fn an_unscoped_change_names_no_path() {
        let payload = RepoChanged::whole_repo("/repo");

        assert_eq!(payload.repo, "/repo");
        assert_eq!(payload.paths, [] as [String; 0]);
    }

    #[test]
    fn a_scoped_change_names_each_path_relative_to_the_repository() {
        let payload = RepoChanged::scoped_to(
            Path::new("/repo"),
            &[PathBuf::from("/repo")],
            &[
                PathBuf::from("/repo/src/main.rs"),
                PathBuf::from("/repo/README.md"),
            ],
        );

        assert_eq!(payload.paths, vec!["README.md", "src/main.rs"]);
    }

    #[test]
    fn a_path_repeated_in_one_batch_is_named_once() {
        let payload = RepoChanged::scoped_to(
            Path::new("/repo"),
            &[PathBuf::from("/repo")],
            &[PathBuf::from("/repo/a.txt"), PathBuf::from("/repo/a.txt")],
        );

        assert_eq!(payload.paths, vec!["a.txt"]);
    }

    #[test]
    fn a_path_outside_the_repository_leaves_the_change_unscoped() {
        let payload = RepoChanged::scoped_to(
            Path::new("/repo"),
            &[PathBuf::from("/repo")],
            &[
                PathBuf::from("/repo/a.txt"),
                PathBuf::from("/elsewhere/b.txt"),
            ],
        );

        assert_eq!(payload, RepoChanged::whole_repo("/repo"));
    }

    // `notify` reports through resolved symlinks, so a repository opened under
    // a symlinked path sees every event arrive under the resolved one.
    #[test]
    fn a_path_reported_under_the_resolved_root_is_still_named() {
        let payload = RepoChanged::scoped_to(
            Path::new("/var/repo"),
            &[
                PathBuf::from("/var/repo"),
                PathBuf::from("/private/var/repo"),
            ],
            &[PathBuf::from("/private/var/repo/a.txt")],
        );

        assert_eq!(payload.repo, "/var/repo");
        assert_eq!(payload.paths, vec!["a.txt"]);
    }

    // Stripping the root against itself yields an empty relative path, which
    // names no file any subscriber can match. It is the same "could not say"
    // condition an empty batch is, so it takes the same answer.
    #[test]
    fn the_repository_root_itself_leaves_the_change_unscoped() {
        let payload = RepoChanged::scoped_to(
            Path::new("/repo"),
            &[PathBuf::from("/repo")],
            &[PathBuf::from("/repo")],
        );

        assert_eq!(payload, RepoChanged::whole_repo("/repo"));
    }

    #[test]
    fn an_empty_batch_leaves_the_change_unscoped() {
        let payload = RepoChanged::scoped_to(Path::new("/repo"), &[PathBuf::from("/repo")], &[]);

        assert_eq!(payload, RepoChanged::whole_repo("/repo"));
    }

    mod starting {
        use super::*;
        use std::sync::atomic::{AtomicBool, Ordering};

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
            watch_in_background_with_registration(
                PathBuf::from(repo),
                app.handle().clone(),
                register,
            )
            .unwrap()
        }

        fn started(
            app: &tauri::App<tauri::test::MockRuntime>,
            repo: &str,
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
                let (release, registration) =
                    held(Err(notify::Error::generic("registration failed")));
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
                let (release, registration) =
                    held(Err(notify::Error::generic("registration failed")));
                let earlier = start(&app, "repo", registration).unwrap();
                started(&app, "repo", registering());

                release.send(()).unwrap();
                earlier.join().unwrap();

                assert_eq!(*reports.lock().unwrap(), Vec::<WatchUnavailable>::new());
                assert_eq!(recorded(&app), ["repo"]);
            }
        }
    }

    mod detached_drop {
        use super::*;
        use std::thread::ThreadId;

        struct RecordsItsDroppingThread(Sender<ThreadId>);

        impl Drop for RecordsItsDroppingThread {
            fn drop(&mut self) {
                self.0.send(std::thread::current().id()).unwrap();
            }
        }

        #[test]
        fn its_value_drops_on_a_thread_other_than_the_owners() {
            let (dropping_thread, dropped_on) = mpsc::channel();

            drop(DetachedDrop::new(RecordsItsDroppingThread(dropping_thread)));

            assert_ne!(dropped_on.recv().unwrap(), std::thread::current().id());
        }
    }

    mod pacer {
        use super::*;

        fn paths(names: &[&str]) -> Changes {
            Changes::Paths(Paths::of(names.iter().map(PathBuf::from)).unwrap())
        }

        #[test]
        fn a_full_refresh_covers_queued_changes_and_leaves_later_ones() {
            let directory = tempfile::tempdir().unwrap();
            let repo = git2::Repository::init(directory.path()).unwrap();
            let (_, writers) = open_for_watching(directory.path()).unwrap();
            let turn = trunk_git::write_gate::wait_for_turn(&repo);
            let (outbox, inbox) = mpsc::channel();
            let (covered, receipt) = oneshot::channel();
            let (delivered, changes) = mpsc::channel();
            outbox.send(Message::CatchUp).unwrap();
            outbox.send(Message::CoverPending(covered)).unwrap();
            outbox
                .send(Message::Changes(paths(&["later.txt"])))
                .unwrap();

            let watcher = std::thread::spawn(move || {
                pace(&inbox, Some(&writers), |batch| {
                    delivered.send(batch).is_ok()
                });
            });
            let covered = receipt.blocking_recv().unwrap();
            drop(turn);
            let released = changes.recv();
            outbox.send(Message::Stop).unwrap();
            watcher.join().unwrap();

            assert_eq!((covered, released.unwrap()), (true, paths(&["later.txt"])));
        }

        #[tokio::test]
        async fn an_abandoned_full_refresh_requests_a_catch_up() {
            let (outbox, inbox) = mpsc::channel();
            let (refresh, ()) = tokio::join!(WatchRefresh::request(outbox), async {
                let Message::CoverPending(covered) = inbox.try_recv().unwrap() else {
                    panic!("the watcher should receive a request to cover its pending batch");
                };
                covered.send(true).unwrap();
            });

            drop(refresh.unwrap());

            assert!(matches!(inbox.try_recv(), Ok(Message::CatchUp)));
        }
    }
}
