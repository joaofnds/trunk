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
use lanes::{Awaited, Lanes, Preference};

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
pub(crate) struct Placement {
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
pub(crate) struct Layout {
    pub placements: OidMap<Placement>,
    pub head_chain: OidSet,
    pub max_columns: usize,
}

/// Assign every commit a column, a colour and its edges.
#[must_use]
pub(crate) fn assign_lanes(input: &PlacementInput) -> Layout {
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
            return c;
        }

        let c = self.free_column_near(parent_col.unwrap_or(0));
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

    fn free_column_near(&mut self, col: usize) -> usize {
        let min_col = self.min_col();

        self.lanes.find_free_column_near(Preference {
            target: col.max(min_col),
            min_col,
        })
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
        let parents = drawn_parents(commit_parents, is_stash);
        let Some((&first_parent, merged_parents)) = parents.split_first() else {
            return;
        };

        edges.push(self.continue_lane(col, first_parent, is_stash));
        for &merged_parent in merged_parents {
            let parent_col = self.column_of_merged_parent(col, merged_parent);
            let edge_type = if parent_col < col {
                EdgeType::MergeLeft
            } else if parent_col > col {
                EdgeType::MergeRight
            } else {
                EdgeType::Straight
            };
            edges.push(GraphEdge {
                from_column: col,
                to_column: parent_col,
                edge_type,
                color_index: self.lanes.drawn_color(parent_col),
                dashed: false,
            });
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
                self.pending_parents.insert(parent_oid, col);
                col
            }
        };
        self.lanes.occupy(
            col,
            Awaited {
                commit: parent_oid,
                dashed: is_stash,
            },
        );

        self.lanes.straight_edge(edge_col, is_stash)
    }

    /// The column of a parent past the first, opening a lane near the merge when no child has
    /// reserved one.
    fn column_of_merged_parent(&mut self, col: usize, parent_oid: Oid) -> usize {
        if let Some(&reserved) = self.pending_parents.get(&parent_oid) {
            return reserved;
        }

        let c = self.free_column_near(col);
        self.lanes.occupy(
            c,
            Awaited {
                commit: parent_oid,
                dashed: false,
            },
        );
        self.pending_parents.insert(parent_oid, c);
        self.lanes.open_lane(c, Some(parent_oid));
        c
    }
}

/// The parents the graph draws a line to. A stash's past the first hold its index and its
/// untracked files, and are no rows of the graph.
pub(crate) fn drawn_parents(parents: &[Oid], is_stash: bool) -> &[Oid] {
    if is_stash {
        &parents[..parents.len().min(1)]
    } else {
        parents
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

#[cfg(test)]
mod tests;
