use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Instant;

use notify::{RecommendedWatcher, Watcher};
use tokio::sync::oneshot;
use trunk_watch::changes::Changes;
use trunk_watch::pacer::Pacer;
use trunk_watch::registration;
use trunk_watch::writers::{Writer, Writers};

use super::detached_drop::DetachedDrop;

pub(super) enum Message {
    Changes(Changes),
    CatchUp,
    CoverPending(oneshot::Sender<bool>),
    Stop,
}

/// A repository's filesystem watch and the thread that paces what it reports.
///
/// Dropping it stops the pacer before it returns. The watch stops on a thread of its
/// own, because notify's macOS watcher waits on fseventsd to unregister its stream,
/// which takes tens of seconds while fseventsd is busy.
pub struct RepoWatcher {
    pub(super) watcher: DetachedDrop<RecommendedWatcher>,
    pub(super) outbox: Sender<Message>,
}

impl RepoWatcher {
    /// `deliver` makes, on the watcher's own thread, what routes a released batch and
    /// answers whether it refreshed a subscriber. `writers` tells who is midway through
    /// writing the repository, and without them a batch never waits for a writer.
    pub(super) fn start<D>(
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
    pub(super) fn catch_up(&self) {
        drop(self.outbox.send(Message::CatchUp));
    }
}

impl Drop for RepoWatcher {
    fn drop(&mut self) {
        drop(self.outbox.send(Message::Stop));
    }
}

/// Hands what `event` changed to the pacer, and nothing for an event that changed nothing.
pub(super) fn forward_changes(pacer: &Sender<Message>, event: notify::Result<notify::Event>) {
    if let Some(changes) = Changes::of(event) {
        drop(pacer.send(Message::Changes(changes)));
    }
}

pub(super) fn pace(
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

#[cfg(test)]
mod tests;
