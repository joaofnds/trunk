//! Review commands over the persistent store.
//!
//! Each command is a thin wire to a function over `&Store` and `&Path`, which is
//! what tests and the command line call. Only this layer holds an `AppHandle`, so
//! only it resolves where the store lives.
//!
//! Reviews are keyed by the repository's canonical path, so a repository opened
//! through a symlink or an alias reaches the same reviews.

mod canonical_path;
mod commits;
mod contents;
mod document;
mod drafts;
mod replies;
mod repo_reviews;
mod reviews;
mod rewrites;
mod snapshots;
mod threads;

pub(crate) use canonical_path::*;
pub(crate) use commits::*;
#[cfg(test)]
pub(crate) use contents::ReviewContents;
pub(crate) use document::*;
pub(crate) use drafts::*;
pub(crate) use replies::*;
pub(crate) use repo_reviews::provenance;
pub(crate) use reviews::*;
pub use rewrites::*;
pub use snapshots::*;
pub use threads::*;
