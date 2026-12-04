//! Telling when the repository changed on disk, the way Trunk's own watcher tells.

mod git_dirs;
mod ignores;
mod pacer;

use std::fmt;
use std::io;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use git2::Repository;
use notify::event::{AccessKind, AccessMode};
use notify::{Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

use git_dirs::{GitDirs, PathKind};
use ignores::Ignores;
use pacer::{Changes, Pacer};

use crate::clock::{self, Stopwatch};

/// What a watch tells the app.
#[derive(Debug)]
pub enum Report {
    /// The repository changed in a way the app shows.
    Changed,
    /// The index changed, and nothing else the app shows, as when the app stages.
    IndexChanged,
    /// The watch could not start, so no change will be reported.
    Unavailable(WatchError),
}

#[derive(Debug)]
pub enum WatchError {
    Open(git2::Error),
    /// The repository's git directories would not resolve to paths to watch.
    Resolve(io::Error),
    Watch(notify::Error),
}

impl From<git2::Error> for WatchError {
    fn from(error: git2::Error) -> Self {
        Self::Open(error)
    }
}

impl From<io::Error> for WatchError {
    fn from(error: io::Error) -> Self {
        Self::Resolve(error)
    }
}

impl From<notify::Error> for WatchError {
    fn from(error: notify::Error) -> Self {
        Self::Watch(error)
    }
}

impl fmt::Display for WatchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open(error) => formatter.write_str(error.message()),
            Self::Resolve(error) => write!(formatter, "{error}"),
            Self::Watch(error) => write!(formatter, "{error}"),
        }
    }
}

/// Watches the repository at `root` on a thread of its own, which nothing waits for, and
/// calls `tell` with each report until `tell` breaks, as it does once nobody listens.
///
/// # Errors
///
/// Returns the error the system gave when the thread would not start.
pub fn start(
    root: PathBuf,
    mut tell: impl FnMut(Report) -> ControlFlow<()> + Send + 'static,
) -> io::Result<()> {
    thread::Builder::new()
        .name("watch".to_owned())
        .spawn(move || {
            if let Err(error) = follow(&root, &mut tell) {
                let _ = tell(Report::Unavailable(error));
            }
        })?;

    Ok(())
}

/// Registers the watch, then tells each change to the repository at `root` that alters
/// what the app shows, until `tell` breaks. The watch then stops on this thread, as
/// stopping one waits on the file system's notifier, which has taken seconds while it was
/// busy.
fn follow(root: &Path, tell: &mut impl FnMut(Report) -> ControlFlow<()>) -> Result<(), WatchError> {
    let git = GitDirs::of(&Repository::open(root)?)?;
    let (sender, events) = mpsc::channel();
    let mut watcher =
        RecommendedWatcher::new(sender, Config::default().with_follow_symlinks(false))?;
    let mut paths = watcher.paths_mut();
    for path in watched_paths(root, &git)? {
        paths.add(&path, RecursiveMode::Recursive)?;
    }
    paths.commit()?;

    let stopwatch = Stopwatch::start();
    let mut follower = Follower::new(root.to_owned(), git);
    follower.catch_up(stopwatch.elapsed());
    loop {
        let event = follower.deadline().map_or_else(
            || events.recv().map_err(RecvTimeoutError::from),
            |deadline| clock::receive_within(&events, deadline.saturating_sub(stopwatch.elapsed())),
        );
        match event {
            Ok(event) => follower.notice(stopwatch.elapsed(), event),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }

        if let Some(report) = follower.take_due(stopwatch.elapsed()).report()
            && tell(report).is_break()
        {
            return Ok(());
        }
    }
}

/// A watch's state between the events the file system reports. Times are how long the
/// watch has run.
struct Follower {
    root: PathBuf,
    roots: Vec<PathBuf>,
    git: GitDirs,
    ignores: Ignores,
    pacer: Pacer,
}

impl Follower {
    fn new(root: PathBuf, git: GitDirs) -> Self {
        Self {
            roots: root_forms(&root),
            root,
            git,
            ignores: Ignores::default(),
            pacer: Pacer::default(),
        }
    }

    fn notice(&mut self, now: Duration, event: notify::Result<Event>) {
        if let Some(changes) = changes_of(event) {
            self.pacer.record(now, changes);
        }
    }

    /// Holds an unknown change, for whatever changed before the watch was registered.
    fn catch_up(&mut self, now: Duration) {
        self.pacer.record(now, Changes::Unknown);
    }

    /// When the held batch next needs looking at, or `None` when nothing is held.
    fn deadline(&self) -> Option<Duration> {
        self.pacer.deadline()
    }

    /// Takes the batch that fell due by `now`, and answers how far it reaches into what
    /// the app shows. A batch reaching anything paces the next.
    fn take_due(&mut self, now: Duration) -> Reach {
        let git = &self.git;
        let git_is_writing = || git.private().join("index.lock").exists();
        let Some(changes) = self.pacer.release(now, git_is_writing) else {
            return Reach::Nothing;
        };
        let reach = reach(&changes, &self.root, &self.roots, git, &mut self.ignores);

        if reach != Reach::Nothing {
            self.pacer.refreshed(now);
        }
        reach
    }
}

/// How far a batch of changes reaches into what the app shows, from least to most.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Reach {
    Nothing,
    /// The index alone, which the app may have just written itself.
    Index,
    Repository,
}

impl Reach {
    /// What to tell the app of a batch with this reach.
    const fn report(self) -> Option<Report> {
        match self {
            Self::Nothing => None,
            Self::Index => Some(Report::IndexChanged),
            Self::Repository => Some(Report::Changed),
        }
    }
}

/// What `event` says changed, or `None` when it changes nothing: an `Access` other than
/// a write's close, which Linux reports as git reads, or an event naming no path.
fn changes_of(event: notify::Result<Event>) -> Option<Changes> {
    let Ok(event) = event else {
        return Some(Changes::Unknown);
    };
    if event.need_rescan() {
        return Some(Changes::Unknown);
    }
    if matches!(event.kind, EventKind::Access(kind) if kind != AccessKind::Close(AccessMode::Write))
        || event.paths.is_empty()
    {
        return None;
    }

    Some(Changes::Paths(event.paths.into_iter().collect()))
}

/// How far `changes` reach into what the app shows: the widest reach of any path in
/// them, where git's bookkeeping and the paths git ignores reach nothing.
fn reach(
    changes: &Changes,
    root: &Path,
    roots: &[PathBuf],
    git: &GitDirs,
    ignores: &mut Ignores,
) -> Reach {
    let Changes::Paths(paths) = changes else {
        return Reach::Repository;
    };
    let ignores = ignores.view(root);
    let is_ignored = |path: &Path| {
        ignores
            .as_ref()
            .is_some_and(|ignores| ignores.ignores(path, roots))
    };

    paths
        .iter()
        .map(|path| match git.classify(path) {
            PathKind::Bookkeeping => Reach::Nothing,
            PathKind::Index => Reach::Index,
            PathKind::Content if is_ignored(path) => Reach::Nothing,
            PathKind::Content => Reach::Repository,
        })
        .max()
        .unwrap_or(Reach::Nothing)
}

/// The paths to watch: the worktree's, and its git directories where they lie outside it.
///
/// # Errors
///
/// Returns the system's error when the worktree's path no longer resolves.
fn watched_paths(root: &Path, git: &GitDirs) -> io::Result<Vec<PathBuf>> {
    let mut paths = vec![root.to_owned()];

    let canonical_root = root.canonicalize()?;
    if !git.common().starts_with(&canonical_root) {
        paths.push(git.common().to_owned());
    }
    if !git.private().starts_with(&canonical_root) && !git.private().starts_with(git.common()) {
        paths.push(git.private().to_owned());
    }

    Ok(paths)
}

/// The forms of `path` a reported event may carry: the path itself, and its canonical
/// form when resolving symlinks yields a different one.
fn root_forms(path: &Path) -> Vec<PathBuf> {
    let mut forms = vec![path.to_owned()];

    if let Ok(canonical) = path.canonicalize()
        && canonical != path
    {
        forms.push(canonical);
    }

    forms
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    use git2::Repository;
    use notify::event::{AccessKind, AccessMode, CreateKind, Flag};
    use notify::{Event, EventKind};
    use tempfile::TempDir;

    use super::git_dirs::GitDirs;
    use super::ignores::Ignores;
    use super::pacer::{Changes, GATHER_WINDOW, PACING_INTERVAL};
    use super::{Follower, Reach, changes_of, reach, root_forms, watched_paths};
    use crate::fixture::{commit_files, fixture};

    /// A repository ignoring `target/`, with `src.rs` committed, and its canonical path.
    fn ignoring_target() -> (TempDir, Repository, PathBuf) {
        let (dir, repo) = fixture();
        commit_files(
            &repo,
            &[
                (".gitignore", Some("target/\n")),
                ("src.rs", Some("fn main() {}\n")),
            ],
            "first",
        );
        let root = dir.path().canonicalize().unwrap();

        (dir, repo, root)
    }

    /// How far a batch of `relative` paths, under the repository's canonical root,
    /// reaches into what the app shows.
    fn reach_of_batch(relative: &[&str]) -> Reach {
        let (_dir, repo, root) = ignoring_target();
        let paths = relative.iter().map(|path| root.join(path)).collect();

        reach(
            &Changes::Paths(paths),
            &root,
            std::slice::from_ref(&root),
            &GitDirs::of(&repo).unwrap(),
            &mut Ignores::default(),
        )
    }

    macro_rules! reach_cases {
        ($($name:ident: $relative:expr => $reach:ident,)*) => {$(
            #[test]
            fn $name() {
                assert_eq!(reach_of_batch(&$relative), Reach::$reach);
            }
        )*};
    }

    reach_cases! {
        an_edited_tracked_file_reaches_the_repository: ["src.rs"] => Repository,
        a_moved_branch_reaches_the_repository: [".git/refs/heads/main"] => Repository,
        one_path_reaching_the_repository_makes_the_batch_reach_it: ["target/app", "src.rs"] => Repository,
        the_index_alone_reaches_the_index: [".git/index"] => Index,
        the_index_with_an_edited_file_reaches_the_repository: [".git/index", "src.rs"] => Repository,
        the_index_with_ignored_output_reaches_the_index: [".git/index", "target/app"] => Index,
        gits_bookkeeping_alone_reaches_nothing: [".git/index.lock", ".git/objects/ab/cdef"] => Nothing,
        build_output_git_ignores_reaches_nothing: ["target/debug/app"] => Nothing,
    }

    #[test]
    fn a_batch_lost_track_of_reaches_the_repository() {
        let (_dir, repo, root) = ignoring_target();

        let reach = reach(
            &Changes::Unknown,
            &root,
            std::slice::from_ref(&root),
            &GitDirs::of(&repo).unwrap(),
            &mut Ignores::default(),
        );

        assert_eq!(reach, Reach::Repository);
    }

    fn event(kind: EventKind, path: &str) -> Event {
        Event::new(kind).add_path(PathBuf::from(path))
    }

    #[test]
    fn a_created_file_is_a_change_to_its_path() {
        let changes = changes_of(Ok(event(EventKind::Create(CreateKind::File), "/r/a")));

        assert_eq!(
            changes,
            Some(Changes::Paths(BTreeSet::from([PathBuf::from("/r/a")])))
        );
    }

    #[test]
    fn a_write_closing_is_a_change_to_its_path() {
        let kind = EventKind::Access(AccessKind::Close(AccessMode::Write));

        let changes = changes_of(Ok(event(kind, "/r/a")));

        assert_eq!(
            changes,
            Some(Changes::Paths(BTreeSet::from([PathBuf::from("/r/a")])))
        );
    }

    #[test]
    fn a_read_is_no_change() {
        let kind = EventKind::Access(AccessKind::Open(AccessMode::Read));

        assert_eq!(changes_of(Ok(event(kind, "/r/a"))), None);
    }

    #[test]
    fn an_event_naming_no_path_is_no_change() {
        assert_eq!(changes_of(Ok(Event::new(EventKind::Any))), None);
    }

    #[test]
    fn a_watch_error_is_an_unknown_change() {
        let error = notify::Error::generic("the backend failed");

        assert_eq!(changes_of(Err(error)), Some(Changes::Unknown));
    }

    #[test]
    fn a_rescan_request_is_an_unknown_change() {
        let kind = EventKind::Access(AccessKind::Open(AccessMode::Read));
        let rescan = event(kind, "/r/a").set_flag(Flag::Rescan);

        assert_eq!(changes_of(Ok(rescan)), Some(Changes::Unknown));
    }

    #[test]
    fn a_repository_is_watched_at_its_worktree_alone_when_git_lives_inside_it() {
        let (_dir, repo, root) = ignoring_target();

        assert_eq!(
            watched_paths(&root, &GitDirs::of(&repo).unwrap()).unwrap(),
            std::slice::from_ref(&root)
        );
    }

    #[test]
    fn a_linked_worktree_is_watched_with_the_git_directories_outside_it() {
        let (dir, repo, _) = ignoring_target();
        let linked_dir = TempDir::new().unwrap();
        let linked_root = linked_dir.path().join("linked");
        repo.worktree("linked", &linked_root, None).unwrap();
        let linked = Repository::open(&linked_root).unwrap();
        let common = dir.path().join(".git").canonicalize().unwrap();

        let watched = watched_paths(&linked_root, &GitDirs::of(&linked).unwrap()).unwrap();

        assert_eq!(watched, [linked_root, common]);
    }

    #[test]
    fn a_worktree_gone_since_its_git_directories_resolved_is_not_watched() {
        let (_dir, repo, root) = ignoring_target();
        let git = GitDirs::of(&repo).unwrap();
        let elsewhere = TempDir::new().unwrap();
        let moved = elsewhere.path().join("moved");
        std::fs::rename(&root, &moved).unwrap();

        let watched = watched_paths(&root, &git);
        std::fs::rename(&moved, &root).unwrap();

        assert!(
            matches!(&watched, Err(error) if error.kind() == std::io::ErrorKind::NotFound),
            "{watched:?}"
        );
    }

    /// A linked worktree whose private git directory was moved away from the shared one
    /// and pointed at by hand, with the directories that hold it, its worktree's path,
    /// and the canonical paths of its shared and private git directories.
    fn worktree_with_its_git_directory_apart() -> (TempDir, TempDir, PathBuf, PathBuf, PathBuf) {
        let (dir, repo, _) = ignoring_target();
        let apart = TempDir::new().unwrap();
        let root = apart.path().join("linked");
        repo.worktree("linked", &root, None).unwrap();
        let common = dir.path().join(".git");
        let private = apart.path().join("private");
        std::fs::rename(common.join("worktrees/linked"), &private).unwrap();
        std::fs::write(
            root.join(".git"),
            format!("gitdir: {}\n", private.display()),
        )
        .unwrap();
        std::fs::write(private.join("commondir"), format!("{}\n", common.display())).unwrap();

        let (common, private) = (
            common.canonicalize().unwrap(),
            private.canonicalize().unwrap(),
        );
        (dir, apart, root, common, private)
    }

    #[test]
    fn a_worktree_whose_git_directory_lies_apart_is_watched_there_too() {
        let (_dir, _apart, root, common, private) = worktree_with_its_git_directory_apart();
        let repo = Repository::open(&root).unwrap();

        let watched = watched_paths(&root, &GitDirs::of(&repo).unwrap()).unwrap();

        assert_eq!(watched, [root, common, private]);
    }

    #[test]
    fn a_path_through_a_symlink_has_its_canonical_form_too() {
        let dir = TempDir::new().unwrap();
        let real = dir.path().join("real");
        std::fs::create_dir(&real).unwrap();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();

        assert_eq!(root_forms(&link), [link, real.canonicalize().unwrap()]);
    }

    #[test]
    fn a_canonical_path_is_its_only_form() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().canonicalize().unwrap();

        assert_eq!(root_forms(&path), std::slice::from_ref(&path));
    }

    mod start {
        use std::ops::ControlFlow;
        use std::sync::mpsc;

        use git2::Repository;
        use tempfile::TempDir;

        use super::super::{Report, WatchError, start};
        use super::ignoring_target;

        /// The first `wanted` reports of a watch of `root`, which it is then told to stop.
        fn reports_from(root: std::path::PathBuf, wanted: usize) -> mpsc::Receiver<Report> {
            let (sender, reports) = mpsc::channel();
            let mut left = wanted;
            start(root, move |report| {
                sender.send(report).unwrap();
                left -= 1;
                if left == 0 {
                    ControlFlow::Break(())
                } else {
                    ControlFlow::Continue(())
                }
            })
            .unwrap();

            reports
        }

        #[test]
        fn a_watch_reports_the_catch_up_and_then_an_edit() {
            let (_dir, _repo, root) = ignoring_target();
            let reports = reports_from(root.clone(), 2);

            let catch_up = reports.recv().unwrap();
            std::fs::write(root.join("src.rs"), "fn main() { edited() }\n").unwrap();
            let edit = reports.recv().unwrap();

            assert!(
                matches!((&catch_up, &edit), (Report::Changed, Report::Changed)),
                "{catch_up:?} {edit:?}"
            );
        }

        #[test]
        fn a_watch_reports_a_write_to_the_index_alone_as_the_index() {
            let (_dir, repo, root) = ignoring_target();
            let reports = reports_from(root, 2);

            let catch_up = reports.recv().unwrap();
            let mut index = repo.index().unwrap();
            index.remove_path(std::path::Path::new("src.rs")).unwrap();
            index.write().unwrap();
            let unstaged = reports.recv().unwrap();

            assert!(
                matches!(
                    (&catch_up, &unstaged),
                    (Report::Changed, Report::IndexChanged)
                ),
                "{catch_up:?} {unstaged:?}"
            );
        }

        #[test]
        fn a_watch_told_to_stop_ends_and_lets_its_listener_go() {
            let (_dir, _repo, root) = ignoring_target();
            let reports = reports_from(root, 1);

            let catch_up = reports.recv();
            let after = reports.recv();

            assert!(
                matches!((&catch_up, &after), (Ok(Report::Changed), Err(_))),
                "{catch_up:?} {after:?}"
            );
        }

        #[test]
        fn a_watch_of_a_path_holding_no_repository_is_unavailable_for_the_reason_git_gives() {
            let dir = TempDir::new().unwrap();
            let git_says = Repository::open(dir.path())
                .err()
                .unwrap()
                .message()
                .to_owned();

            let report = reports_from(dir.path().to_owned(), 1).recv().unwrap();

            assert!(
                matches!(
                    &report,
                    Report::Unavailable(error @ WatchError::Open(_)) if error.to_string() == git_says
                ),
                "{report:?}"
            );
        }
    }

    mod follower {
        use std::path::{Path, PathBuf};
        use std::time::Duration;

        use notify::event::{DataChange, ModifyKind};
        use notify::{Event, EventKind};
        use tempfile::TempDir;

        use super::{Follower, GATHER_WINDOW, GitDirs, PACING_INTERVAL, Reach, ignoring_target};

        const fn ms(millis: u64) -> Duration {
            Duration::from_millis(millis)
        }

        /// A follower of the repository `ignoring_target` makes, and its canonical root.
        fn follower() -> (TempDir, Follower, PathBuf) {
            let (dir, repo, root) = ignoring_target();
            let follower = Follower::new(root.clone(), GitDirs::of(&repo).unwrap());

            (dir, follower, root)
        }

        /// The file system's report that the file at `relative`, under `root`, was written.
        fn written(root: &Path, relative: &str) -> Event {
            let kind = EventKind::Modify(ModifyKind::Data(DataChange::Content));

            Event::new(kind).add_path(root.join(relative))
        }

        #[test]
        fn an_edit_is_reported_once_its_batch_is_due() {
            let (_dir, mut follower, root) = follower();

            follower.notice(ms(0), Ok(written(&root, "src.rs")));

            assert_eq!(follower.take_due(GATHER_WINDOW), Reach::Repository);
        }

        #[test]
        fn a_write_to_the_index_alone_is_reported_as_the_index() {
            let (_dir, mut follower, root) = follower();

            follower.notice(ms(0), Ok(written(&root, ".git/index")));

            assert_eq!(follower.take_due(GATHER_WINDOW), Reach::Index);
        }

        #[test]
        fn a_reported_write_to_the_index_paces_the_next_batch() {
            let (_dir, mut follower, root) = follower();
            follower.notice(ms(0), Ok(written(&root, ".git/index")));
            follower.take_due(ms(100));
            follower.notice(ms(110), Ok(written(&root, "src.rs")));

            let paced = follower.take_due(ms(110) + GATHER_WINDOW);
            let due = follower.take_due(ms(100) + PACING_INTERVAL);

            assert_eq!((paced, due), (Reach::Nothing, Reach::Repository));
        }

        #[test]
        fn gits_bookkeeping_alone_is_never_reported() {
            let (_dir, mut follower, root) = follower();

            follower.notice(ms(0), Ok(written(&root, ".git/objects/ab/cdef")));

            assert_eq!(follower.take_due(ms(5_000)), Reach::Nothing);
        }

        #[test]
        fn a_batch_that_was_not_reported_does_not_pace_the_next() {
            let (_dir, mut follower, root) = follower();
            follower.notice(ms(0), Ok(written(&root, ".git/objects/ab/cdef")));
            follower.take_due(ms(100));

            follower.notice(ms(110), Ok(written(&root, "src.rs")));

            assert_eq!(
                follower.take_due(ms(110) + GATHER_WINDOW),
                Reach::Repository
            );
        }

        #[test]
        fn a_reported_batch_paces_the_next() {
            let (_dir, mut follower, root) = follower();
            follower.notice(ms(0), Ok(written(&root, "src.rs")));
            follower.take_due(ms(100));
            follower.notice(ms(110), Ok(written(&root, "src.rs")));

            let paced = follower.take_due(ms(110) + GATHER_WINDOW);
            let due = follower.take_due(ms(100) + PACING_INTERVAL);

            assert_eq!((paced, due), (Reach::Nothing, Reach::Repository));
        }

        #[test]
        fn a_follower_holding_nothing_waits_without_a_deadline() {
            let (_dir, follower, _root) = follower();

            assert_eq!(follower.deadline(), None);
        }

        #[test]
        fn the_catch_up_after_registering_is_reported() {
            let (_dir, mut follower, _root) = follower();

            follower.catch_up(ms(0));

            assert_eq!(follower.take_due(GATHER_WINDOW), Reach::Repository);
        }

        #[test]
        fn a_due_batch_waits_for_git_to_release_the_index_lock() {
            let (_dir, mut follower, root) = follower();
            let lock = root.join(".git/index.lock");
            std::fs::write(&lock, "").unwrap();
            follower.notice(ms(0), Ok(written(&root, "src.rs")));

            let locked = follower.take_due(GATHER_WINDOW);
            std::fs::remove_file(&lock).unwrap();
            let released = follower.take_due(GATHER_WINDOW + ms(5));

            assert_eq!((locked, released), (Reach::Nothing, Reach::Repository));
        }
    }
}
