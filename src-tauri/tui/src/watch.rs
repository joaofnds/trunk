//! Telling when the repository changed on disk, the way Trunk's own watcher tells.

use std::fmt;
use std::io;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use git2::Repository;
use notify::{Event, RecommendedWatcher, Watcher};
use trunk_watch::changes::Changes;
use trunk_watch::git_dirs::{GitDirs, PathKind};
use trunk_watch::ignores::Ignores;
use trunk_watch::pacer::Pacer;
use trunk_watch::registration;
use trunk_watch::roots::watched_paths;
use trunk_watch::writers::Writers;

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
    let repo = Repository::open(root)?;
    let git = GitDirs::of(&repo)?;
    let writers = Writers::of(&repo);
    let (sender, events) = mpsc::channel();
    let mut watcher = RecommendedWatcher::new(sender, registration::config())?;
    registration::register(&mut watcher, &watched_paths(root, &git)?)?;

    let stopwatch = Stopwatch::start();
    let mut follower = Follower::new(root, git, writers);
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
    git: GitDirs,
    ignores: Ignores,
    writers: Writers,
    pacer: Pacer,
}

impl Follower {
    fn new(root: &Path, git: GitDirs, writers: Writers) -> Self {
        Self {
            git,
            ignores: Ignores::of(root),
            writers,
            pacer: Pacer::default(),
        }
    }

    fn notice(&mut self, now: Duration, event: notify::Result<Event>) {
        if let Some(changes) = Changes::of(event) {
            self.pacer.record(now, changes);
        }
    }

    /// Holds an unscoped change, for whatever changed before the watch was registered.
    fn catch_up(&mut self, now: Duration) {
        self.pacer.record(now, Changes::Unscoped);
    }

    /// When the held batch next needs looking at, or `None` when nothing is held.
    fn deadline(&self) -> Option<Duration> {
        self.pacer.deadline()
    }

    /// Takes the batch that fell due by `now`, and answers how far it reaches into what
    /// the app shows. A batch reaching anything paces the next.
    fn take_due(&mut self, now: Duration) -> Reach {
        let mut reach_of_batch = Reach::Nothing;

        self.pacer.release(
            now,
            || self.writers.current(),
            |changes| {
                reach_of_batch = reach(&self.git, &mut self.ignores, changes);
                reach_of_batch != Reach::Nothing
            },
        );

        reach_of_batch
    }
}

/// How far `changes` reach into what the app shows of the worktree `git` and `ignores`
/// belong to: the widest reach of any path in them, where git's bookkeeping and the
/// paths git ignores reach nothing.
fn reach(git: &GitDirs, ignores: &mut Ignores, changes: Changes) -> Reach {
    let Changes::Paths(paths) = changes else {
        return Reach::Repository;
    };

    let ignores = ignores.view().ok();
    let is_ignored = |path: &Path| {
        ignores
            .as_ref()
            .is_some_and(|ignores| ignores.ignores(path))
    };

    paths
        .into_iter()
        .map(|path| match git.classify(&path) {
            PathKind::Bookkeeping => Reach::Nothing,
            PathKind::Index => Reach::Index,
            PathKind::Worktree if is_ignored(&path) => Reach::Nothing,
            PathKind::Refs | PathKind::GitState | PathKind::Worktree => Reach::Repository,
        })
        .fold(Reach::Nothing, Ord::max)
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

#[cfg(test)]
mod tests;
