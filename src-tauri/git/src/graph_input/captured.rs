use std::collections::BTreeMap;
use std::sync::Arc;

use git2::Oid;
use serde::{Deserialize, Serialize};

use super::{CommitFacts, GraphSource};
use crate::oid_map::OidSet;
use crate::placement::PlacementInput;
use crate::types::RefLabel;

/// One fixture's committed input: the capture, plus the `wipCount` the app would pass
/// alongside the layout.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FixtureInput {
    #[serde(rename = "wipCount")]
    pub wip_count: usize,
    pub capture: CapturedGraph,
}

/// The committed form of a `GraphSource`.
///
/// Every map is a `BTreeMap` and `stashes` is in the order git lists them rather than the
/// algorithm's set, so two captures of one repository produce the same bytes. This
/// shape never appears on a production path — routing the app through it would cost an
/// OID round-trip per commit on every graph refresh.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapturedGraph {
    pub oids: Vec<String>,
    pub parents: BTreeMap<String, Vec<String>>,
    pub stashes: Vec<String>,
    pub head_tip: Option<String>,
    pub tracked_upstream: Option<String>,
    pub worktree_dirty: bool,
    pub commits: BTreeMap<String, CommitFacts>,
    pub refs: BTreeMap<String, Vec<RefLabel>>,
}

impl CapturedGraph {
    pub fn from_source(source: &GraphSource) -> Self {
        let placement = &source.placement;

        Self {
            oids: placement.oids.iter().map(hex).collect(),
            parents: placement
                .parents
                .iter()
                .map(|(oid, ps)| (hex(oid), ps.iter().map(hex).collect()))
                .collect(),
            stashes: source.stash_order.iter().map(hex).collect(),
            head_tip: placement.head_tip.as_ref().map(hex),
            tracked_upstream: placement.tracked_upstream.as_ref().map(hex),
            worktree_dirty: placement.worktree_dirty,
            commits: source
                .commits
                .iter()
                .map(|(oid, facts)| (hex(oid), CommitFacts::clone(facts)))
                .collect(),
            refs: source
                .refs
                .iter()
                .map(|(oid, labels)| (hex(oid), labels.clone()))
                .collect(),
        }
    }

    pub fn to_source(&self) -> GraphSource {
        let stash_order: Vec<Oid> = self.stashes.iter().map(|s| parse_oid(s)).collect();

        GraphSource {
            placement: PlacementInput {
                oids: self.oids.iter().map(|s| parse_oid(s)).collect(),
                parents: self
                    .parents
                    .iter()
                    .map(|(oid, ps)| (parse_oid(oid), ps.iter().map(|p| parse_oid(p)).collect()))
                    .collect(),
                stashes: stash_order.iter().copied().collect::<OidSet>(),
                head_tip: self.head_tip.as_deref().map(parse_oid),
                tracked_upstream: self.tracked_upstream.as_deref().map(parse_oid),
                worktree_dirty: self.worktree_dirty,
            },
            commits: self
                .commits
                .iter()
                .map(|(oid, facts)| (parse_oid(oid), Arc::new(facts.clone())))
                .collect(),
            refs: self
                .refs
                .iter()
                .map(|(oid, labels)| (parse_oid(oid), labels.clone()))
                .collect(),
            stash_order,
        }
    }
}

/// `Oid::from_str` accepts 1 to 40 hex characters and zero-pads the rest, so a truncated
/// OID would parse cleanly into a different commit. The length check is what stops that.
fn parse_oid(hex: &str) -> Oid {
    assert_eq!(hex.len(), 40, "graph_input: malformed oid {hex}");

    Oid::from_str(hex).unwrap_or_else(|_| panic!("graph_input: malformed oid {hex}"))
}

fn hex(oid: &Oid) -> String {
    oid.to_string()
}

#[cfg(test)]
mod tests;
