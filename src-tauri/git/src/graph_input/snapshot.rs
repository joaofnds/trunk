use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use git2::Oid;
use serde::Serialize;

use super::hydration::{commit_facts, hydrate, page_oids};
use super::{CommitFacts, GraphSource, RefVisibility, apply_visibility};
use crate::placement;
use crate::types::{GraphResult, RefLabel};

/// A captured history and its clean and dirty lane placements, each laid out the first
/// time an observation of that worktree state asks for it.
///
/// Row facts are hydrated only when a caller requests them; worktree changes select a plan
/// without walking or cloning the history again, and lay it out only once per history.
#[derive(Debug, Clone)]
pub struct GraphSnapshot {
    capture: Arc<GraphSource>,
    visible: Arc<GraphSource>,
    layouts: Arc<[OnceLock<placement::Layout>; 2]>,
    positions: Arc<HashMap<Oid, usize>>,
    visibility: RefVisibility,
    worktree_dirty: bool,
}

/// Explicit full-graph serialization, used by graph capture and fixture tools.
impl Serialize for GraphSnapshot {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.layout().serialize(serializer)
    }
}

impl GraphSnapshot {
    #[must_use]
    pub fn new(capture: GraphSource, visibility: RefVisibility) -> Self {
        let worktree_dirty = capture.placement.worktree_dirty;
        Self::prepare(Arc::new(capture), visibility, worktree_dirty)
    }

    /// The same history under another visibility, preserving its latest worktree state.
    #[must_use]
    pub fn with_visibility(&self, visibility: RefVisibility) -> Self {
        Self::prepare(Arc::clone(&self.capture), visibility, self.worktree_dirty)
    }

    /// The same history under another worktree observation, its layout laid out now if no
    /// earlier observation of that state did; the immutable history remains shared.
    #[must_use]
    pub fn with_worktree_dirty(&self, worktree_dirty: bool) -> Self {
        Self {
            worktree_dirty,
            ..self.clone()
        }
        .laid_out()
    }

    #[must_use]
    pub const fn worktree_dirty(&self) -> bool {
        self.worktree_dirty
    }

    #[must_use]
    pub const fn visibility(&self) -> &RefVisibility {
        &self.visibility
    }

    /// History identity and the worktree observation, used by publication fences.
    #[must_use]
    pub fn same_capture_as(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.capture, &other.capture) && self.worktree_dirty == other.worktree_dirty
    }

    /// Whether both hold the same captured history, whatever their visibility or
    /// worktree observation.
    #[must_use]
    pub fn same_history_as(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.capture, &other.capture)
    }

    /// Every captured commit's facts, hidden refs' commits included, for a reader
    /// that must tell a rewritten commit from a hidden one.
    #[must_use]
    pub fn captured_commits(&self) -> &HashMap<Oid, Arc<CommitFacts>> {
        &self.capture.commits
    }

    /// Visible history order, without hydrating rows or cloning commit text.
    #[must_use]
    pub fn oids(&self) -> &[Oid] {
        &self.visible.placement.oids
    }

    /// Facts for history search; querying does not materialize graph rows.
    pub fn commits(&self) -> impl Iterator<Item = (Oid, &CommitFacts, &[RefLabel])> {
        self.oids().iter().map(|&oid| {
            (
                oid,
                commit_facts(&self.visible, oid),
                self.visible.refs.get(&oid).map_or(&[][..], Vec::as_slice),
            )
        })
    }

    #[must_use]
    pub fn page(&self, offset: usize, limit: usize) -> GraphResult {
        hydrate(
            &self.visible,
            self.plan(),
            page_oids(&self.visible, offset, limit),
        )
    }

    /// The row a commit sits in, when the graph shows it.
    #[must_use]
    pub fn row_of(&self, oid: Oid) -> Option<usize> {
        self.positions.get(&oid).copied()
    }

    /// Requested review members in graph order, without hydrating unrelated history.
    #[must_use]
    pub fn select(&self, oids: impl Iterator<Item = Oid>) -> GraphResult {
        let mut positions: Vec<_> = oids
            .filter_map(|oid| self.positions.get(&oid).copied())
            .collect();

        positions.sort_unstable();
        positions.dedup();

        let oids: Vec<_> = positions
            .into_iter()
            .map(|position| self.oids()[position])
            .collect();

        hydrate(&self.visible, self.plan(), &oids)
    }

    /// Materialize the full graph only for callers explicitly asking for every row.
    #[must_use]
    pub fn layout(&self) -> GraphResult {
        self.page(0, usize::MAX)
    }

    fn prepare(capture: Arc<GraphSource>, visibility: RefVisibility, worktree_dirty: bool) -> Self {
        let visible = if visibility.is_empty() {
            Arc::clone(&capture)
        } else {
            Arc::new(apply_visibility(&capture, &visibility))
        };
        let positions = Arc::new(
            visible
                .placement
                .oids
                .iter()
                .enumerate()
                .map(|(index, &oid)| (oid, index))
                .collect(),
        );

        Self {
            capture,
            visible,
            layouts: Arc::new([OnceLock::new(), OnceLock::new()]),
            positions,
            visibility,
            worktree_dirty,
        }
        .laid_out()
    }

    /// This observation with its own plan laid out, so that reading its rows never lays out
    /// a history while a reader waits.
    fn laid_out(self) -> Self {
        self.plan();
        self
    }

    /// Lay out the worktree state this observation does not hold, so that a later
    /// observation of it only selects its plan. Meant to run off the path a user waits on.
    pub fn lay_out_unobserved_worktree_state(&self) {
        self.plan_for(!self.worktree_dirty);
    }

    fn plan(&self) -> &placement::Layout {
        self.plan_for(self.worktree_dirty)
    }

    /// The layout for `worktree_dirty`, laid out the first time it is asked for.
    fn plan_for(&self, worktree_dirty: bool) -> &placement::Layout {
        self.layouts[usize::from(worktree_dirty)].get_or_init(|| {
            let mut input = self.visible.placement.clone();
            input.worktree_dirty = worktree_dirty;
            placement::assign_lanes(&input)
        })
    }
}

#[cfg(test)]
mod tests;
