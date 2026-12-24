//! What the app holds for as long as it runs: the repositories it has open and what it has
//! read from each.

mod commit_cache;
mod commit_stats;
#[cfg(test)]
mod fixture;
mod graph_cache;
mod graph_read;
mod open_repos;
mod rebuild;
mod ref_visibility;
mod review_store;

use std::sync::Mutex;

pub use crate::remote_ops::RemoteOps;
pub use commit_cache::*;
pub(crate) use commit_stats::*;
pub use graph_cache::*;
pub(crate) use graph_read::*;
pub use open_repos::*;
pub use rebuild::*;
pub use ref_visibility::*;
pub use review_store::*;

/// Remote reservations span execution and graph publication, exclude aliases and
/// linked worktrees sharing a common Git directory, and own cancellation.
pub struct RunningOp(pub Mutex<RemoteOps>);
