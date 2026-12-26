mod commit_stats;
#[cfg(test)]
pub(crate) mod fixture;
mod graph_cache;
mod graph_read;
mod graph_revision;
mod open_repos;
mod published_graphs;
mod rebuild;
mod ref_visibility;
mod repo_session;
mod review_store;
mod session_id;

use std::sync::Mutex;

pub use crate::remote_ops::RemoteOps;
pub(crate) use commit_stats::*;
pub use graph_cache::*;
pub(crate) use graph_read::*;
pub use graph_revision::GraphRevision;
pub use open_repos::*;
pub use published_graphs::*;
pub use rebuild::*;
pub use ref_visibility::*;
pub(crate) use repo_session::RepoSession;
pub use review_store::*;
pub use session_id::SessionId;

/// Remote reservations span execution and graph publication, exclude aliases and
/// linked worktrees sharing a common Git directory, and own cancellation.
pub struct RunningOp(pub Mutex<RemoteOps>);
