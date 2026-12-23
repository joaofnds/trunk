//! Watches each open repository on disk and tells the rest of the app what changed in it.

mod ref_reconciliation;
mod repo_changed;
mod routing;
mod start;
mod watch_refresh;
mod watches;

pub use repo_changed::{RepoChanged, publish_worktree_change};
pub use start::{WATCH_UNAVAILABLE, WatchUnavailable, stop_watcher, watch_in_background};
pub use watches::{WatcherState, Watches};
