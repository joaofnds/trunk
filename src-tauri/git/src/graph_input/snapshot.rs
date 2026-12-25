use std::sync::{Arc, OnceLock};

use git2::Oid;
use serde::Serialize;

use super::hydration::{commit_facts, hydrate, page_oids};
use super::{CommitFacts, GraphSource, RefVisibility, apply_visibility};
use crate::graph_layout::{GraphResult, RefLabel};
use crate::oid_map::OidMap;
use crate::placement;

#[derive(Debug, Clone)]
pub struct GraphSnapshot {
    capture: Arc<GraphSource>,
    visible: Arc<GraphSource>,
    layouts: Arc<[OnceLock<placement::Layout>; 2]>,
    positions: Arc<OidMap<usize>>,
    visibility: RefVisibility,
    worktree_dirty: bool,
}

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

    #[must_use]
    pub fn with_visibility(&self, visibility: RefVisibility) -> Self {
        Self::prepare(Arc::clone(&self.capture), visibility, self.worktree_dirty)
    }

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

    #[must_use]
    pub fn same_capture_as(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.capture, &other.capture) && self.worktree_dirty == other.worktree_dirty
    }

    #[must_use]
    pub fn same_history_as(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.capture, &other.capture)
    }

    /// Every captured commit's facts, hidden refs' commits included, for a reader
    /// that must tell a rewritten commit from a hidden one.
    #[must_use]
    pub fn captured_commits(&self) -> &OidMap<Arc<CommitFacts>> {
        &self.capture.commits
    }

    #[must_use]
    pub fn oids(&self) -> &[Oid] {
        &self.visible.placement.oids
    }

    pub(crate) fn commits(&self) -> impl Iterator<Item = (Oid, &CommitFacts, &[RefLabel])> {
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

    #[must_use]
    pub fn row_of(&self, oid: Oid) -> Option<usize> {
        self.positions.get(&oid).copied()
    }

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
