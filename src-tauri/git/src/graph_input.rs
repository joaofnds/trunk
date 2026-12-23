//! The commit facts lane assignment does not read, and the hydration that turns a layout
//! back into `GraphResult`.
//!
//! `GraphSource` is everything `graph::snapshot` learns from a repository. Production builds it
//! with `graph::capture`; the golden suite parses it from a committed file. Both reach the
//! same `layout`, so a golden stays evidence about production for that half of the pipeline.

mod captured;
mod hydration;
mod snapshot;
mod visibility;

use std::collections::HashMap;
use std::sync::Arc;

use git2::Oid;
use serde::{Deserialize, Serialize};

pub use captured::{CapturedGraph, FixtureInput};
pub use hydration::layout;
pub use snapshot::GraphSnapshot;
pub use visibility::{RefVisibility, apply_visibility};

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
/// page member is ever hydrated. `stash_order` carries `stash_foreach`'s order, which
/// the algorithm does not need and the serialized form does — a `HashSet`'s iteration
/// order would differ between processes.
#[derive(Debug, Clone, Default)]
pub struct GraphSource {
    pub placement: PlacementInput,
    pub commits: HashMap<Oid, Arc<CommitFacts>>,
    pub refs: HashMap<Oid, Vec<RefLabel>>,
    pub stash_order: Vec<Oid>,
}
