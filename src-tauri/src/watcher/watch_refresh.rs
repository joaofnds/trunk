use std::time::Duration;

use tokio::sync::oneshot;
use trunk_watch::watch::Requests;

/// Upper bound on how long pull waits for a busy watcher before refreshing on its own.
const COVER_PENDING_TIMEOUT: Duration = Duration::from_millis(50);

/// A full refresh can cover changes already queued by this watch. If the refresh
/// fails or is cancelled, ask the same watch to report the repository as changed.
pub(crate) struct WatchRefresh {
    watch: Requests,
    restore_on_drop: bool,
}

impl WatchRefresh {
    pub(super) async fn request(watch: Requests) -> Self {
        let (covered, receipt) = oneshot::channel();
        watch.cover_pending(move |held| covered.send(held).is_ok());
        let mut refresh = Self {
            watch,
            restore_on_drop: true,
        };
        // An acknowledgement can cross the timeout. Keep the fallback armed until the
        // full refresh succeeds if the caller cannot tell whether the batch was covered.
        if let Ok(receipt) = tokio::time::timeout(COVER_PENDING_TIMEOUT, receipt).await {
            refresh.restore_on_drop = receipt.unwrap_or(false);
        }
        refresh
    }

    pub(crate) fn complete(mut self) {
        self.restore_on_drop = false;
    }
}

impl Drop for WatchRefresh {
    fn drop(&mut self) {
        if self.restore_on_drop {
            self.watch.catch_up();
        }
    }
}

#[cfg(test)]
mod tests;
