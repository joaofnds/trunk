//! The columns the walk is drawing down: who holds each, its colour and what claimed it.

use std::collections::HashMap;

use git2::Oid;

use crate::types::{EdgeType, GraphEdge};

/// The commit a lane is waiting for, and whether the lane is drawn dashed.
///
/// The commit that takes the lane sets the flag, so a stash's line down to its parent is
/// dashed and every other line is solid.
type LaneSlot = Option<(Oid, bool)>;

pub(super) struct Lanes {
    slots: Vec<LaneSlot>,
    colors: HashMap<usize, usize>,
    /// The commit that opened the lane each column holds now. It is written wherever
    /// `colors` takes a new colour, so a column one branch freed and another took names
    /// the branch that holds it.
    claims: HashMap<usize, Oid>,
    next_color: usize,
}

impl Lanes {
    /// Colour 0 belongs to HEAD's own chain, so the first colour handed out is 1.
    pub(super) fn new() -> Self {
        Self {
            slots: Vec::new(),
            colors: HashMap::new(),
            claims: HashMap::new(),
            next_color: 1,
        }
    }

    /// How many columns the walk has used. A lane is freed in place and never removed, so
    /// this only grows.
    pub(super) const fn width(&self) -> usize {
        self.slots.len()
    }

    /// Keep column 0 for HEAD's chain before the walk reaches any of it.
    pub(super) fn reserve_head_lane(&mut self) {
        self.slots.push(None);
        self.colors.insert(0, 0);
    }

    /// Draw the head lane in a colour of its own until the walk reaches HEAD's tip.
    pub(super) fn recolor_head_lane(&mut self) {
        self.colors.insert(0, self.next_color);
        self.next_color += 1;
    }

    /// Give column 0 back its own colour and claim at HEAD's tip.
    ///
    /// An extension above the tip has already claimed the column for itself, so without this
    /// the tip would carry the extension's claim instead of naming its own ref.
    pub(super) fn begin_head_chain(&mut self, head_tip: Oid) {
        self.colors.insert(0, 0);
        self.claims.insert(0, head_tip);
    }

    /// Find a free column nearest to `target`, spiraling outward (±1, ±2, …).
    /// Inspired by gitamine's `insertCommit` proximity search — keeps branches
    /// compact by placing new lanes near related commits instead of at the first
    /// globally-available slot.
    /// `min_col` prevents placement below a minimum column index. Column 0 belongs to the HEAD
    /// lane, which `head_lane_extension` may widen past HEAD's own ancestry; anything that lane
    /// does not claim is placed from column 1 up.
    pub(super) fn find_free_column_near(&mut self, target: usize, min_col: usize) -> usize {
        // Try target column first
        if target >= min_col {
            if target >= self.slots.len() {
                self.slots.resize(target + 1, None);
                return target;
            }
            if self.slots[target].is_none() {
                return target;
            }
        }
        // Spiral outward: +1, -1, +2, -2, ...
        for delta in 1usize.. {
            // Try right (target + delta)
            let right = target + delta;
            if right >= self.slots.len() {
                self.slots.resize(right + 1, None);
                return right;
            }
            if self.slots[right].is_none() {
                return right;
            }
            // Try left (target - delta), if within bounds and above min_col
            if delta <= target {
                let left = target - delta;
                if left >= min_col && self.slots[left].is_none() {
                    return left;
                }
            }
        }
        unreachable!("spiral search always terminates by extending slots")
    }

    /// Open a lane at `col`: take the next colour and record what claimed it.
    ///
    /// A lane's colour and its claim are one event seen twice, a new line of history starting
    /// at this column, so they are taken together. Assigning a colour without moving the claim
    /// leaves a reused column drawn in the new branch's colour under the old branch's name.
    ///
    /// `claim` is `None` for a stash, which takes a lane without naming one: it is a state
    /// rather than a line of history. Opening with no claim still clears the column's previous
    /// one, since a stash reusing a column a branch just freed must not leave that branch's
    /// claim for the commit below the stash to inherit.
    pub(super) fn open_lane(&mut self, col: usize, claim: Option<Oid>) {
        self.colors.insert(col, self.next_color);
        self.next_color += 1;

        match claim {
            Some(oid) => {
                self.claims.insert(col, oid);
            }
            None => {
                self.claims.remove(&col);
            }
        }
    }

    /// Name `oid` as the opener of the lane at `col` unless a commit above already did.
    ///
    /// Column 0 is reserved before the walk starts and so is never seen being opened: the
    /// first row to land there names it.
    pub(super) fn claim_if_unclaimed(&mut self, col: usize, oid: Oid) {
        self.claims.entry(col).or_insert(oid);
    }

    pub(super) fn claim(&self, col: usize) -> Option<Oid> {
        self.claims.get(&col).copied()
    }

    pub(super) fn color(&self, col: usize) -> Option<usize> {
        self.colors.get(&col).copied()
    }

    pub(super) fn is_free(&self, col: usize) -> bool {
        col >= self.slots.len() || self.slots[col].is_none()
    }

    pub(super) fn widen_to(&mut self, columns: usize) {
        self.slots.resize(columns, None);
    }

    pub(super) fn occupy(&mut self, col: usize, awaited: Oid, dashed: bool) {
        self.slots[col] = Some((awaited, dashed));
    }

    pub(super) fn free(&mut self, col: usize) {
        self.slots[col] = None;
    }

    pub(super) fn forget_color(&mut self, col: usize) {
        self.colors.remove(&col);
    }

    /// The edges `oid`'s row draws for the lanes beside its own, which ends every lane that
    /// was waiting for `oid`.
    ///
    /// A lane waiting for `oid` belongs to a child that forked from it, so it draws as a fork
    /// out of `oid`'s column. Any other lane passes the row by.
    pub(super) fn edges_beside(&mut self, oid: Oid, col: usize) -> Vec<GraphEdge> {
        let mut edges: Vec<GraphEdge> = Vec::new();
        let mut fork_in_cols: Vec<usize> = Vec::new();
        for (other_col, slot) in self.slots.iter().enumerate() {
            let Some(&(occupant, dashed)) = slot.as_ref().filter(|_| other_col != col) else {
                continue;
            };

            if occupant != oid {
                edges.push(self.straight_edge(other_col, dashed));
                continue;
            }

            fork_in_cols.push(other_col);
            let edge_type = if other_col < col {
                EdgeType::ForkLeft
            } else {
                EdgeType::ForkRight
            };
            edges.push(self.crossing_edge(edge_type, col, other_col, dashed));
        }

        for fork_in_col in fork_in_cols {
            self.free(fork_in_col);
            self.forget_color(fork_in_col);
        }

        edges
    }

    /// The edge that carries the lane at `col` straight down through a row.
    pub(super) fn straight_edge(&self, col: usize, dashed: bool) -> GraphEdge {
        self.crossing_edge(EdgeType::Straight, col, col, dashed)
    }

    /// An edge out of the row's column into the lane at `to_column`, in that lane's colour.
    pub(super) fn crossing_edge(
        &self,
        edge_type: EdgeType,
        from_column: usize,
        to_column: usize,
        dashed: bool,
    ) -> GraphEdge {
        GraphEdge {
            from_column,
            to_column,
            edge_type,
            color_index: self.color(to_column).unwrap_or(to_column),
            dashed,
        }
    }
}
