//! The background fetch, its command and its worker as the app runs them, against isolated
//! local remotes.

#[cfg(unix)]
mod beside_a_user_fetch;
#[cfg(unix)]
mod beside_local_changes;
mod beside_user_operations;
#[cfg(unix)]
mod cancelling;
#[path = "../common/mod.rs"]
mod common;
mod failures;
mod fixtures;
mod linked_worktrees;
mod publishing_ref_changes;
mod visibility;
#[cfg(unix)]
mod worker_environment;
