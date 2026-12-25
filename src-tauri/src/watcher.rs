//! Watches each open repository on disk and tells the rest of the app what changed in it.

mod ref_reconciliation;
mod repo_changed;
mod routing;
mod start;
mod watch_refresh;
mod watches;

pub(crate) use repo_changed::REPO_CHANGED;
pub use repo_changed::{RepoChanged, WatchedRepository, publish_worktree_change};
pub use start::watch_in_background;
pub(crate) use start::{WATCH_UNAVAILABLE, WatchUnavailable, stop_watcher};
pub use watches::WatcherState;
