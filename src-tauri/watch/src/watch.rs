//! A watch of one repository, from its registration to its end.

use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Instant;

use git2::Repository;
use notify::{RecommendedWatcher, Watcher};

use crate::batch::{Batch, Filter};
use crate::changes::Changes;
use crate::error::WatchError;
use crate::follower::Follower;
use crate::git_dirs::GitDirs;
use crate::registration;
use crate::roots::watched_paths;
use crate::writers::Writers;

enum Message {
    Changes(Changes),
    CatchUp,
    CoverPending(Box<dyn FnOnce(bool) -> bool + Send>),
    Stop,
}

/// A registered watch of a repository, whose changes wait until [`Watch::follow`] reads
/// them.
///
/// Registering one and dropping one both wait on the file system's notifier, which on
/// macOS has taken tens of seconds while it was busy. A watch therefore stays on the
/// thread that made it, which nothing should wait for.
pub struct Watch {
    git: GitDirs,
    follower: Follower,
    inbox: Receiver<Message>,
    requests: Requests,
    _watcher: RecommendedWatcher,
}

impl Watch {
    /// Watches the repository at `root`, with `register` telling the watcher which paths
    /// to watch, as [`registration::register`] does.
    ///
    /// # Errors
    ///
    /// Returns why the repository would not open, its directories would not resolve, or
    /// the watcher would not start.
    pub fn of(
        root: &Path,
        register: impl FnOnce(&mut RecommendedWatcher, &[PathBuf]) -> notify::Result<()>,
    ) -> Result<Self, WatchError> {
        let repo = Repository::open(root)?;
        let git = GitDirs::of(&repo)?;
        let paths = watched_paths(root, &git)?;

        let (outbox, inbox) = mpsc::channel();
        let reports = outbox.clone();
        let mut watcher = RecommendedWatcher::new(
            move |event| {
                if let Some(changes) = Changes::of(event) {
                    drop(reports.send(Message::Changes(changes)));
                }
            },
            registration::config(),
        )?;
        register(&mut watcher, &paths)?;

        Ok(Self {
            follower: Follower::new(Filter::of(root, git.clone()), Writers::of(&repo)),
            git,
            inbox,
            requests: Requests(outbox),
            _watcher: watcher,
        })
    }

    #[must_use]
    pub const fn git_dirs(&self) -> &GitDirs {
        &self.git
    }

    /// What asks things of this watch from another thread while it is followed.
    #[must_use]
    pub fn requests(&self) -> Requests {
        self.requests.clone()
    }

    /// Hands `deliver` each batch of changes as it falls due, until `deliver` breaks or
    /// the watch is told to stop. The first is unscoped, for what changed before the watch
    /// was registered.
    #[expect(
        clippy::disallowed_methods,
        reason = "this loop is the real clock and the real timed wait, and its follower takes the time as an argument"
    )]
    pub fn follow(mut self, mut deliver: impl FnMut(Batch) -> ControlFlow<()>) {
        let started = Instant::now();
        self.follower.catch_up(started.elapsed());

        loop {
            let message = self.follower.deadline().map_or_else(
                || self.inbox.recv().map_err(RecvTimeoutError::from),
                |deadline| {
                    self.inbox
                        .recv_timeout(deadline.saturating_sub(started.elapsed()))
                },
            );

            match message {
                Ok(Message::Changes(changes)) => self.follower.record(started.elapsed(), changes),
                Ok(Message::CatchUp) => self.follower.catch_up(started.elapsed()),
                Ok(Message::CoverPending(receipt)) => self.follower.cover_pending(receipt),
                Err(RecvTimeoutError::Timeout) => {}
                Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => return,
            }

            if let Some(batch) = self.follower.take_due(started.elapsed())
                && deliver(batch).is_break()
            {
                return;
            }
        }
    }
}

/// Asks things of a watch. Asking one that ended does nothing.
#[derive(Clone)]
pub struct Requests(Sender<Message>);

impl Requests {
    /// Has the watch deliver an unscoped batch.
    pub fn catch_up(&self) {
        drop(self.0.send(Message::CatchUp));
    }

    /// Has the watch drop the changes it holds, for a refresh that is about to read them.
    /// `receipt` runs on the watch's thread with whether it held any, and answers whether
    /// the refresh still waited to hear. The changes stay when it did not. A watch that
    /// ended drops `receipt` unrun.
    pub fn cover_pending(&self, receipt: impl FnOnce(bool) -> bool + Send + 'static) {
        drop(self.0.send(Message::CoverPending(Box::new(receipt))));
    }

    /// Ends the watch, and stops it on its own thread.
    pub fn stop(&self) {
        drop(self.0.send(Message::Stop));
    }
}

#[cfg(test)]
mod tests;
