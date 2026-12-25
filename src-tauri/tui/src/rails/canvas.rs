use super::cell::{
    Cell, DOWN, DOWN_LEFT, DOWN_RIGHT, LEFT, LEFT_RIGHT, RIGHT, Shape, UP, UP_DOWN, UP_LEFT,
    UP_RIGHT, directions,
};
use super::{Link, Marker, Node, lane_x};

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

#[derive(Clone, Copy)]
pub(super) struct Point {
    pub(super) row: usize,
    pub(super) x: usize,
}

impl Point {
    const fn toward(self, other: Self) -> u8 {
        if other.row < self.row {
            UP
        } else if other.row > self.row {
            DOWN
        } else if other.x < self.x {
            LEFT
        } else {
            RIGHT
        }
    }
}

pub(super) struct Ends<'a> {
    pub(super) child: (usize, &'a Node),
    pub(super) parent: (usize, &'a Node),
}

pub(super) struct Canvas {
    joints: Vec<Vec<Joint>>,
}

impl Canvas {
    pub(super) fn new(width: usize, height: usize) -> Self {
        Self {
            joints: vec![vec![Joint::default(); width]; height],
        }
    }

    pub(super) fn link(&mut self, ends: &Ends<'_>, link: &Link) {
        let (child_row, child_node) = ends.child;
        let (parent_row, parent_node) = ends.parent;
        debug_assert!(
            child_row <= parent_row,
            "a parent's row is above its child's"
        );
        let lanes = Lanes {
            child_x: lane_x(child_node.column),
            parent_x: lane_x(parent_node.column),
        };
        let Lanes { child_x, parent_x } = lanes;

        let mut cells = Vec::new();
        if child_x == parent_x {
            cells.extend((child_row..=parent_row).map(|row| Point { row, x: child_x }));
        } else if child_node.marker == Marker::Merge {
            cells.extend(lanes.between().map(|x| Point { row: child_row, x }));
            cells.extend((child_row + 1..=parent_row).map(|row| Point { row, x: parent_x }));
        } else {
            cells.extend((child_row..parent_row).map(|row| Point { row, x: child_x }));
            cells.extend(lanes.between().map(|x| Point { row: parent_row, x }));
        }

        self.path(&cells, link);
    }

    fn path(&mut self, cells: &[Point], link: &Link) {
        for (index, &cell) in cells.iter().enumerate() {
            let before = index.checked_sub(1).map(|before| cells[before]);
            let after = cells.get(index + 1).copied();
            let edges = before.map_or(0, |other| cell.toward(other))
                | after.map_or(0, |other| cell.toward(other));

            let joint = &mut self.joints[cell.row][cell.x];
            match pair(edges) {
                Some(pair) => joint.pairs |= pair,
                None => joint.ends |= edges,
            }
            joint.color = link.color;
            joint.solid |= !link.dashed;
        }
    }

    pub(super) fn lines(&self, row: usize) -> Vec<Cell> {
        self.joints[row].iter().map(|joint| joint.cell()).collect()
    }

    pub(super) fn edges(&self, point: Point) -> u8 {
        let joint = self.joints[point.row][point.x];

        directions(joint.pairs) | joint.ends
    }
}

#[derive(Clone, Copy)]
struct Lanes {
    child_x: usize,
    parent_x: usize,
}

impl Lanes {
    fn between(self) -> Box<dyn Iterator<Item = usize>> {
        let Self { child_x, parent_x } = self;
        if child_x <= parent_x {
            Box::new(child_x..=parent_x)
        } else {
            Box::new((parent_x..=child_x).rev())
        }
    }
}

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
