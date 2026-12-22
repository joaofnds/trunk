use std::sync::mpsc::Sender;
use std::time::Duration;

use tokio::sync::oneshot;

use super::repo_watcher::Message;

/// Upper bound on how long pull waits for a busy watcher before refreshing on its own.
const COVER_PENDING_TIMEOUT: Duration = Duration::from_millis(50);

/// A full refresh can cover changes already queued by this watch. If the refresh
/// fails or is cancelled, ask the same watch to report the repository as changed.
pub(crate) struct WatchRefresh {
    outbox: Sender<Message>,
    restore_on_drop: bool,
}

impl WatchRefresh {
    pub(super) async fn request(outbox: Sender<Message>) -> Option<Self> {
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

#[cfg(test)]
mod tests;
