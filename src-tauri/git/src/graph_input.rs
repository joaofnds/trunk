//! The commit facts lane assignment does not read, and the hydration that turns a layout
//! back into `GraphResult`.
//!
//! `GraphSource` is everything the pipeline learns from a repository. Production builds it
//! with `graph::capture_remembering`; the golden suite parses it from a committed file. Both
//! reach the same `layout`, so a golden stays evidence about production for that half of the
//! pipeline.

#[cfg(any(test, feature = "test-util"))]
mod captured;
#[cfg(test)]
mod drawn_rows;
#[cfg(test)]
pub(crate) mod hand_walk;
mod hydration;
mod snapshot;
mod visibility;

use std::sync::Arc;

use git2::Oid;
use serde::{Deserialize, Serialize};

#[cfg(any(test, feature = "test-util"))]
pub use captured::{CapturedGraph, FixtureInput};
pub use hydration::layout;
pub use snapshot::GraphSnapshot;
pub use visibility::RefVisibility;
pub(crate) use visibility::apply_visibility;

use crate::oid_map::OidMap;
use crate::placement::PlacementInput;
use crate::types::RefLabel;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommitFacts {
    pub summary: String,
    pub body: Option<String>,
    pub author_name: String,
    pub author_email: String,
    pub author_timestamp: i64,
}

/// Everything one walk reads from a repository.
///
/// `commits` is keyed over the walk members; `refs` is filtered to them, since only a
/// page member is ever hydrated. `stash_order` carries the order git lists stashes in,
/// which the algorithm does not need and the serialized form does — a `HashSet`'s iteration
/// order would differ between processes.
#[derive(Debug, Clone, Default)]
pub struct GraphSource {
    pub placement: PlacementInput,
    pub commits: OidMap<Arc<CommitFacts>>,
    pub refs: OidMap<Vec<RefLabel>>,
    pub stash_order: Vec<Oid>,
}

#[cfg(test)]
mod tests;
