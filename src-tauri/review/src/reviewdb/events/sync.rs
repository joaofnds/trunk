//! What a test asks a subscription, to tell "no event" from "not yet" without
//! waiting on a duration.

use std::io::Write;
use std::os::unix::net::UnixStream;

use super::caller::SYNC_BYTE;
use super::{StoreEvent, StoreEvents};

/// Comfortably more than a full accept queue takes to drain.
const ATTEMPTS: usize = 512;

impl StoreEvents {
    /// The event already queued, if any.
    #[must_use]
    pub fn try_recv(&self) -> Option<StoreEvent> {
        self.receiver.try_recv().ok()
    }

    /// The revision this subscriber has accounted for, whether by reading it at
    /// subscribe or by announcing its way up to it. A commit above it that has no
    /// event has been lost.
    ///
    /// # Panics
    ///
    /// Panics when the revision lock is poisoned.
    #[must_use]
    pub fn baseline(&self) -> Option<i64> {
        *self.last_revision.lock().unwrap()
    }

    /// Block until every ring delivered so far has been processed. `false` means the
    /// feed has ended and no further events can arrive.
    ///
    /// The listener takes connections in order, so once it has processed this one it
    /// has processed every ring before it. The connection carries a mark because a
    /// plain ring would make the listener check the revision, and a test would then
    /// see an event even with ringing disabled.
    #[must_use]
    pub fn sync(&self) -> bool {
        // Every sync acknowledges, so an ack from an earlier one may be waiting.
        while self.synced.try_recv().is_ok() {}

        let Some(mut stream) = self.connect() else {
            return false;
        };
        if stream.write_all(&[SYNC_BYTE]).is_err() {
            return false;
        }
        drop(stream);

        self.synced.recv().is_ok()
    }

    /// A connection to the listener. A subscriber whose accept queue is full refuses
    /// exactly as a dead one does, so a refusal is tried again while it drains.
    fn connect(&self) -> Option<UnixStream> {
        for _ in 0..ATTEMPTS {
            if let Ok(stream) = UnixStream::connect(&self.socket_path) {
                return Some(stream);
            }

            // Yield rather than spin: the listener needs the CPU to drain.
            std::thread::yield_now();
        }

        None
    }
}
