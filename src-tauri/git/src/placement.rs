//! Lane assignment for the commit graph, as a pure function over plain data.
//!
//! The algorithm needs no repository: it reads a walk order, a parent map and a stash
//! set, and returns a column, a colour and edges per commit. `graph.rs` gathers those
//! values from git2; a test can write them as a literal.

use std::hash::BuildHasherDefault;

use git2::Oid;

use crate::oid_map::{OidMap, OidSet};
use crate::types::{EdgeType, GraphEdge};

mod head_lane;
mod lanes;

use head_lane::{head_chain, head_lane_extension};
use lanes::Lanes;

/// Everything lane assignment reads.
///
/// `oids` is a walk order: every child before its parents.
///
/// `parents` carries full, unfiltered parent lists and is total over every oid the
/// algorithm looks up: `oids` plus the first-parent chains above `head_tip` and
/// `tracked_upstream`.
#[derive(Debug, Clone, Default)]
pub struct PlacementInput {
    pub oids: Vec<Oid>,
    pub parents: OidMap<Vec<Oid>>,
    pub stashes: OidSet,
    pub head_tip: Option<Oid>,
    pub tracked_upstream: Option<Oid>,
    pub worktree_dirty: bool,
}

#[derive(Debug, Clone)]
pub struct Placement {
    pub column: usize,
    pub color_index: usize,
    pub edges: Vec<GraphEdge>,
    pub is_branch_tip: bool,
    pub is_stash: bool,
    /// The commit that claimed this lane, which every row below inherits until the lane
    /// ends. A column is claimed once, by a tip, and freed for reuse afterwards, so this
    /// identifies the line of history a row belongs to where the column alone cannot:
    /// two unrelated branches can hold one column at different rows.
    ///
    /// An OID rather than a ref, because the algorithm reads no refs at all. `graph_input`
    /// resolves it against the ref map, which is where ref labels live.
    pub lane_claim: Option<Oid>,
}

#[derive(Debug, Clone)]
pub struct Layout {
    pub placements: OidMap<Placement>,
    pub head_chain: OidSet,
    pub max_columns: usize,
}

/// Assign every commit a column, a colour and its edges.
///
/// # Panics
///
/// Panics when the parent map holds a cycle. The walk is bounded by the map's
/// own size, so a chain longer than that cannot be history and is a bug in
/// whatever built the input rather than a shape to render.
#[must_use]
pub fn assign_lanes(input: &PlacementInput) -> Layout {
    let mut walk = LaneWalk::new(input);
    for &oid in &input.oids {
        walk.place(oid);
    }

    Layout {
        placements: walk.placements,
        head_chain: walk.head_chain,
        max_columns: walk.lanes.width(),
    }
}

struct LaneWalk<'a> {
    input: &'a PlacementInput,
    head_chain: OidSet,
    /// The commits above HEAD's tip that share its lane, newest first.
    head_lane_ext: Vec<Oid>,
    lanes: Lanes,
    /// The column a child already reserved for each commit the walk has yet to reach.
    pending_parents: OidMap<usize>,
    placements: OidMap<Placement>,
}

impl<'a> LaneWalk<'a> {
    fn new(input: &'a PlacementInput) -> Self {
        let head_chain = head_chain(input);
        let (head_lane_ext, ext_is_upstream) = head_lane_extension(input);

        let mut lanes = Lanes::new();
        let mut pending_parents = OidMap::default();
        if !head_chain.is_empty() {
            lanes.reserve_head_lane();
            for &hc_oid in &head_chain {
                pending_parents.insert(hc_oid, 0);
            }
            for &ext_oid in &head_lane_ext {
                pending_parents.insert(ext_oid, 0);
            }
            // Only the tracked upstream is the same line of work as HEAD, so only it keeps
            // HEAD's colour.
            if !head_lane_ext.is_empty() && !ext_is_upstream {
                lanes.recolor_head_lane();
            }
        }

        Self {
            input,
            head_chain,
            head_lane_ext,
            lanes,
            pending_parents,
            placements: OidMap::with_capacity_and_hasher(
                input.oids.len(),
                BuildHasherDefault::new(),
            ),
        }
    }

    fn place(&mut self, oid: Oid) {
        let commit_parents = parent_list(&self.input.parents, oid);
        let is_stash = self.input.stashes.contains(&oid);

        let col = self
            .pending_parents
            .remove(&oid)
            .unwrap_or_else(|| self.start_lane(oid, commit_parents.first().copied(), is_stash));
        if col >= self.lanes.width() {
            self.lanes.widen_to(col + 1);
        }
        self.name_lane(col, oid, is_stash);

        let is_root_commit = commit_parents.is_empty();
        let is_branch_tip = is_root_commit || self.lanes.is_free(col);
        let color_index = self.lanes.color(col).unwrap_or(0);
        let lane_claim = self.lanes.claim(col);

        let mut edges = self.lanes.edges_beside(oid, col);
        self.lanes.free(col);
        self.descend(col, commit_parents, is_stash, &mut edges);

        self.placements.insert(
            oid,
            Placement {
                column: col,
                color_index,
                edges,
                is_branch_tip,
                is_stash,
                lane_claim,
            },
        );
    }

    /// The column for a commit no child reserved one for: a branch tip or a stash.
    ///
    /// A stash that can sit on its parent's own line takes that column and opens no lane.
    fn start_lane(&mut self, oid: Oid, parent_oid: Option<Oid>, is_stash: bool) -> usize {
        let parent_col = parent_oid.and_then(|pid| self.pending_parents.get(&pid).copied());

        if is_stash
            && let Some(c) = parent_col
            && self.can_inline(parent_oid, c)
        {
            if c >= self.lanes.width() {
                self.lanes.widen_to(c + 1);
            }
            return c;
        }

        let min_col = self.min_col();
        let target = parent_col.unwrap_or(0).max(min_col);
        let c = self.lanes.find_free_column_near(target, min_col);
        self.lanes.open_lane(c, (!is_stash).then_some(oid));
        c
    }

    /// Whether a stash can sit in its parent's column, joined to it by a straight dashed line.
    ///
    /// The clauses together say that no row between the stash and its parent claims that
    /// column. Read `.claude/rules/commit-graph.md` before narrowing or widening one: each
    /// looks redundant, and none is.
    fn can_inline(&self, parent_oid: Option<Oid>, parent_col: usize) -> bool {
        let Self {
            input,
            head_chain,
            head_lane_ext,
            ..
        } = self;
        let ext_tip = head_lane_ext.first().copied();

        !input.worktree_dirty
            && (head_lane_ext.is_empty() || ext_tip == parent_oid)
            && parent_oid.is_some_and(|p| !head_chain.contains(&p) || input.head_tip == Some(p))
            && self.lanes.is_free(parent_col)
    }

    /// The first column a lane that is not HEAD's may take.
    fn min_col(&self) -> usize {
        usize::from(!self.head_chain.is_empty())
    }

    /// Record which commit the lane at `col` is named after.
    ///
    /// A stash names nothing. A clean worktree inlines it at the top of the lane it hangs off,
    /// where a claim of its own would rename every commit on the branch below it.
    fn name_lane(&mut self, col: usize, oid: Oid, is_stash: bool) {
        if self.input.head_tip == Some(oid) {
            self.lanes.begin_head_chain(oid);
        }
        if !is_stash {
            self.lanes.claim_if_unclaimed(col, oid);
        }
    }

    /// Hand each parent a column and draw the edge that reaches it.
    fn descend(
        &mut self,
        col: usize,
        commit_parents: &[Oid],
        is_stash: bool,
        edges: &mut Vec<GraphEdge>,
    ) {
        // A stash has 2 or 3 parents and is no merge: past the first they hold its index and
        // untracked files, which the graph never draws.
        let is_merge = !is_stash && commit_parents.len() >= 2;
        let parents: &[Oid] = if is_stash {
            &commit_parents[..commit_parents.len().min(1)]
        } else {
            commit_parents
        };

        let mut col_reoccupied = false;
        for (idx, &parent_oid) in parents.iter().enumerate() {
            if idx == 0 {
                edges.push(self.continue_lane(col, parent_oid, is_stash));
                col_reoccupied = true;
            } else {
                let parent_col = self.column_of_merged_parent(col, parent_oid);
                let edge_type = parent_edge_type(is_merge, col, parent_col);
                edges.push(self.lanes.crossing_edge(edge_type, col, parent_col, false));
            }
        }

        if parents.is_empty() && !col_reoccupied {
            self.lanes.forget_color(col);
        }
    }

    /// Keep the lane at `col` running down to the commit's first parent.
    ///
    /// The lane stays here even when another column already holds the parent, since the parent
    /// draws the fork into this lane once the walk reaches it.
    fn continue_lane(&mut self, col: usize, parent_oid: Oid, is_stash: bool) -> GraphEdge {
        let edge_col = match self.pending_parents.get(&parent_oid) {
            Some(&existing_col) if existing_col == col => existing_col,
            Some(_) => col,
            None => {
                if col >= self.lanes.width() {
                    self.lanes.widen_to(col + 1);
                }
                self.pending_parents.insert(parent_oid, col);
                col
            }
        };
        self.lanes.occupy(col, parent_oid, is_stash);

        self.lanes.straight_edge(edge_col, is_stash)
    }

    /// The column of a parent past the first, opening a lane near the merge when no child has
    /// reserved one.
    fn column_of_merged_parent(&mut self, col: usize, parent_oid: Oid) -> usize {
        if let Some(&reserved) = self.pending_parents.get(&parent_oid) {
            return reserved;
        }

        let min_col = self.min_col();
        let target = col.max(min_col);
        let c = self.lanes.find_free_column_near(target, min_col);
        self.lanes.occupy(c, parent_oid, false);
        self.pending_parents.insert(parent_oid, c);
        self.lanes.open_lane(c, Some(parent_oid));
        c
    }
}

const fn parent_edge_type(is_merge: bool, col: usize, parent_col: usize) -> EdgeType {
    if is_merge {
        if parent_col < col {
            EdgeType::MergeLeft
        } else if parent_col > col {
            EdgeType::MergeRight
        } else {
            EdgeType::Straight
        }
    } else if parent_col < col {
        EdgeType::ForkLeft
    } else if parent_col > col {
        EdgeType::ForkRight
    } else {
        EdgeType::Straight
    }
}

/// The parent list recorded for `oid`. An oid the walk lists with no entry here is a
/// malformed input, not a repository state, so it fails loudly rather than laying out as a
/// root.
fn parent_list(parents: &OidMap<Vec<Oid>>, oid: Oid) -> &[Oid] {
    parents
        .get(&oid)
        .unwrap_or_else(|| panic!("placement: no parent list for {oid}"))
}
