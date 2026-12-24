//! The lines between the rows, drawn segment by segment.

use super::cell::{
    Cell, DOWN, DOWN_LEFT, DOWN_RIGHT, LEFT, LEFT_RIGHT, RIGHT, Shape, UP, UP_DOWN, UP_LEFT,
    UP_RIGHT, directions,
};
use super::{Link, Marker, Node, lane_x};

/// The line segments meeting in one cell, before they become a glyph.
#[derive(Debug, Clone, Copy, Default)]
struct Joint {
    pairs: u8,
    ends: u8,
    color: usize,
    solid: bool,
}

impl Joint {
    const fn cell(self) -> Cell {
        let shape = if self.pairs == 0 && self.ends == 0 {
            Shape::Empty
        } else {
            Shape::Lines {
                pairs: self.pairs,
                ends: self.ends,
                solid: self.solid,
            }
        };

        Cell {
            shape,
            color: self.color,
        }
    }
}

/// The nodes a link joins, each with its row.
pub(super) struct Ends<'a> {
    pub(super) child: (usize, &'a Node),
    pub(super) parent: (usize, &'a Node),
}

pub(super) struct Canvas {
    joints: Vec<Vec<Joint>>,
}

impl Canvas {
    pub(super) fn new(rows: usize, width: usize) -> Self {
        Self {
            joints: vec![vec![Joint::default(); width]; rows],
        }
    }

    /// The GUI's three connection shapes: a straight run down one lane; a merge, which
    /// crosses its own row to the parent's lane and turns down it; and a fork, which runs
    /// down its own lane and turns across the parent's row.
    pub(super) fn link(&mut self, ends: &Ends<'_>, link: &Link) {
        let (child_row, child_node) = ends.child;
        let (parent_row, parent_node) = ends.parent;
        debug_assert!(
            child_row <= parent_row,
            "a parent's row is above its child's"
        );
        let child_x = lane_x(child_node.column);
        let parent_x = lane_x(parent_node.column);

        let mut cells = Vec::new();
        if child_x == parent_x {
            cells.extend((child_row..=parent_row).map(|row| (row, child_x)));
        } else if child_node.marker == Marker::Merge {
            cells.extend(across(child_x, parent_x).map(|x| (child_row, x)));
            cells.extend((child_row + 1..=parent_row).map(|row| (row, parent_x)));
        } else {
            cells.extend((child_row..parent_row).map(|row| (row, child_x)));
            cells.extend(across(child_x, parent_x).map(|x| (parent_row, x)));
        }

        self.path(&cells, link);
    }

    /// Draws `link` through `cells`, each next to the one before. Each cell joins the edges
    /// toward its neighbours on the path; the first and last join only one.
    fn path(&mut self, cells: &[(usize, usize)], link: &Link) {
        for (index, &cell) in cells.iter().enumerate() {
            let before = index.checked_sub(1).map(|before| cells[before]);
            let after = cells.get(index + 1).copied();
            let edges = before.map_or(0, |other| toward(cell, other))
                | after.map_or(0, |other| toward(cell, other));

            let (row, x) = cell;
            let joint = &mut self.joints[row][x];
            match pair(edges) {
                Some(pair) => joint.pairs |= pair,
                None => joint.ends |= edges,
            }
            joint.color = link.color;
            joint.solid |= !link.dashed;
        }
    }

    /// What each cell of `row` draws, before the row's node is put on it.
    pub(super) fn lines(&self, row: usize) -> Vec<Cell> {
        self.joints[row].iter().map(|joint| joint.cell()).collect()
    }

    /// The cell edges the lines drawn at `x` in `row` leave by.
    pub(super) fn edges(&self, row: usize, x: usize) -> u8 {
        let joint = self.joints[row][x];

        directions(joint.pairs) | joint.ends
    }
}

/// The cells from `from` to `to` inclusive, in that order, either way.
fn across(from: usize, to: usize) -> Box<dyn Iterator<Item = usize>> {
    if from <= to {
        Box::new(from..=to)
    } else {
        Box::new((to..=from).rev())
    }
}

/// The edge of `cell` that faces `other`, its neighbour.
const fn toward(cell: (usize, usize), other: (usize, usize)) -> u8 {
    if other.0 < cell.0 {
        UP
    } else if other.0 > cell.0 {
        DOWN
    } else if other.1 < cell.1 {
        LEFT
    } else {
        RIGHT
    }
}

/// The line joining two edges, or `None` for a lone edge.
const fn pair(edges: u8) -> Option<u8> {
    match edges {
        0b0011 => Some(UP_DOWN),
        0b1100 => Some(LEFT_RIGHT),
        0b0101 => Some(UP_LEFT),
        0b1001 => Some(UP_RIGHT),
        0b0110 => Some(DOWN_LEFT),
        0b1010 => Some(DOWN_RIGHT),
        _ => None,
    }
}
