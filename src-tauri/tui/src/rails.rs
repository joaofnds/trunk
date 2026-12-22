//! The graph column drawn in terminal cells: two per lane, one for the lane itself and
//! one for the gap a horizontal run crosses.

/// What a row's node is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marker {
    Commit,
    Merge,
    Stash,
    Wip,
}

/// A line from a row down to the row its parent sits on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub parent_row: usize,
    pub color: usize,
    pub dashed: bool,
}

/// One row of the graph: where its node sits and the links leaving it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub column: usize,
    pub color: usize,
    pub marker: Marker,
    pub links: Vec<Link>,
}

/// The characters the graph is drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glyphs {
    /// Unicode box drawing and geometric shapes, which every terminal font has. A node is a
    /// dot in the middle of its cell, so it never touches the lines above and below it.
    Box,
    /// The branch drawing characters, U+F5D0 to U+F60D, which kitty, Ghostty and terminals
    /// built on them draw themselves: a node with lines out to the cell edges, and a curve
    /// beside a straight line in one cell.
    Branch,
}

const UP: u8 = 1;
const DOWN: u8 = 2;
const LEFT: u8 = 4;
const RIGHT: u8 = 8;

/// Two cell edges one line joins: straight through, or turning a corner.
const UP_DOWN: u8 = 1;
const LEFT_RIGHT: u8 = 2;
const UP_LEFT: u8 = 4;
const UP_RIGHT: u8 = 8;
const DOWN_LEFT: u8 = 16;
const DOWN_RIGHT: u8 = 32;

/// What one terminal cell of the graph column draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Empty,
    /// A row's node, and the cell edges its lines leave by.
    Node {
        marker: Marker,
        edges: u8,
    },
    /// Lines crossing the cell, each joining two of its edges. An end that stops in the
    /// cell rather than crossing it is in `ends`.
    Lines {
        pairs: u8,
        ends: u8,
        solid: bool,
    },
}

/// One terminal cell of the graph column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub shape: Shape,
    pub color: usize,
}

impl Cell {
    #[must_use]
    pub const fn is_empty(self) -> bool {
        matches!(self.shape, Shape::Empty)
    }

    /// The cell with a line into its node from the left edge, where a ref's rule meets it.
    #[must_use]
    pub const fn joined_from_left(self) -> Self {
        match self.shape {
            Shape::Node { marker, edges } => Self {
                shape: Shape::Node {
                    marker,
                    edges: edges | LEFT,
                },
                color: self.color,
            },
            Shape::Empty | Shape::Lines { .. } => self,
        }
    }

    #[must_use]
    pub const fn glyph(self, glyphs: Glyphs) -> char {
        match (self.shape, glyphs) {
            (Shape::Empty, _) => ' ',
            (Shape::Node { marker, edges }, Glyphs::Branch) => branch_node(marker, edges),
            (Shape::Node { marker, .. }, Glyphs::Box) => marker_glyph(marker),
            (Shape::Lines { pairs, ends, solid }, Glyphs::Branch) => {
                match branch_lines(pairs, solid) {
                    Some(glyph) => glyph,
                    None => box_lines(directions(pairs) | ends, solid),
                }
            }
            (Shape::Lines { pairs, ends, solid }, Glyphs::Box) => {
                box_lines(directions(pairs) | ends, solid)
            }
        }
    }
}

/// The line segments meeting in one cell, before they become a glyph.
#[derive(Debug, Clone, Copy, Default)]
struct Joint {
    pairs: u8,
    ends: u8,
    color: usize,
    solid: bool,
}

struct Canvas {
    joints: Vec<Vec<Joint>>,
}

impl Canvas {
    fn new(rows: usize, width: usize) -> Self {
        Self {
            joints: vec![vec![Joint::default(); width]; rows],
        }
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

    /// The GUI's three connection shapes: a straight run down one lane; a merge, which
    /// crosses its own row to the parent's lane and turns down it; and a fork, which runs
    /// down its own lane and turns across the parent's row.
    fn link(&mut self, child: (usize, &Node), parent: (usize, &Node), link: &Link) {
        let (child_row, child_node) = child;
        let (parent_row, parent_node) = parent;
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

/// Every edge the lines in `pairs` reach.
const fn directions(pairs: u8) -> u8 {
    let mut edges = 0;
    if pairs & UP_DOWN != 0 {
        edges |= UP | DOWN;
    }
    if pairs & LEFT_RIGHT != 0 {
        edges |= LEFT | RIGHT;
    }
    if pairs & UP_LEFT != 0 {
        edges |= UP | LEFT;
    }
    if pairs & UP_RIGHT != 0 {
        edges |= UP | RIGHT;
    }
    if pairs & DOWN_LEFT != 0 {
        edges |= DOWN | LEFT;
    }
    if pairs & DOWN_RIGHT != 0 {
        edges |= DOWN | RIGHT;
    }
    edges
}

/// The branch drawing glyph for these lines, or `None` where the set has none: a line
/// straight across another is the box-drawing cross, as the GUI draws one over the other.
const fn branch_lines(pairs: u8, solid: bool) -> Option<char> {
    const VERTICAL: u8 = UP_DOWN;
    const HORIZONTAL: u8 = LEFT_RIGHT;

    let glyph = match pairs {
        VERTICAL if solid => '│',
        VERTICAL => '┊',
        HORIZONTAL if solid => '─',
        HORIZONTAL => '┄',
        DOWN_RIGHT => '╭',
        DOWN_LEFT => '╮',
        UP_RIGHT => '╰',
        UP_LEFT => '╯',
        0b00_1001 => '\u{F5DA}', // │ and ╰
        0b10_0001 => '\u{F5DB}', // │ and ╭
        0b10_1000 => '\u{F5DC}', // ╰ and ╭
        0b00_0101 => '\u{F5DD}', // │ and ╯
        0b01_0001 => '\u{F5DE}', // │ and ╮
        0b01_0100 => '\u{F5DF}', // ╯ and ╮
        0b01_0010 => '\u{F5E0}', // ─ and ╮
        0b10_0010 => '\u{F5E1}', // ─ and ╭
        0b11_0000 => '\u{F5E2}', // ╭ and ╮
        0b00_0110 => '\u{F5E3}', // ─ and ╯
        0b00_1010 => '\u{F5E4}', // ─ and ╰
        0b00_1100 => '\u{F5E5}', // ╰ and ╯
        0b00_1101 => '\u{F5E6}', // │, ╰ and ╯
        0b11_0001 => '\u{F5E7}', // │, ╭ and ╮
        0b01_0110 => '\u{F5E8}', // ─, ╮ and ╯
        0b10_1010 => '\u{F5E9}', // ─, ╰ and ╭
        0b10_0101 => '\u{F5EA}', // │, ╯ and ╭
        0b01_1001 => '\u{F5EB}', // │, ╮ and ╰
        0b10_0110 => '\u{F5EC}', // ─, ╭ and ╯
        0b01_1010 => '\u{F5ED}', // ─, ╮ and ╰
        0b00_0011 => '┼',
        _ => return None,
    };
    Some(glyph)
}

/// A stash's link is dashed where it runs straight; a corner or a crossing has no
/// dashed form in the box-drawing set.
const fn box_lines(directions: u8, solid: bool) -> char {
    const VERTICAL: u8 = UP | DOWN;
    const HORIZONTAL: u8 = LEFT | RIGHT;
    const VERTICAL_LEFT: u8 = VERTICAL | LEFT;
    const VERTICAL_RIGHT: u8 = VERTICAL | RIGHT;
    const HORIZONTAL_UP: u8 = HORIZONTAL | UP;
    const HORIZONTAL_DOWN: u8 = HORIZONTAL | DOWN;

    match directions {
        0 => ' ',
        UP | DOWN | VERTICAL if solid => '│',
        UP | DOWN | VERTICAL => '┊',
        LEFT | RIGHT | HORIZONTAL if solid => '─',
        LEFT | RIGHT | HORIZONTAL => '┄',
        0b0101 => '╯',
        0b1001 => '╰',
        0b0110 => '╮',
        0b1010 => '╭',
        VERTICAL_LEFT => '┤',
        VERTICAL_RIGHT => '├',
        HORIZONTAL_UP => '┴',
        HORIZONTAL_DOWN => '┬',
        _ => '┼',
    }
}

/// A commit's dot, filled, or a merge's, hollow as the GUI draws it, reaching `edges`. The
/// set orders its sixteen edge combinations so each has a filled glyph then a hollow one,
/// from U+F5EE. A stash and the WIP row keep their own shapes, which the set lacks.
const fn branch_node(marker: Marker, edges: u8) -> char {
    const ORDER: [u8; 16] = [
        0,
        RIGHT,
        LEFT,
        LEFT | RIGHT,
        DOWN,
        UP,
        UP | DOWN,
        RIGHT | DOWN,
        LEFT | DOWN,
        RIGHT | UP,
        LEFT | UP,
        UP | DOWN | RIGHT,
        UP | DOWN | LEFT,
        LEFT | RIGHT | DOWN,
        LEFT | RIGHT | UP,
        UP | DOWN | LEFT | RIGHT,
    ];

    let hollow = match marker {
        Marker::Commit => 0,
        Marker::Merge => 1,
        Marker::Stash | Marker::Wip => return marker_glyph(marker),
    };
    let mut index = 0;
    while ORDER[index] != edges {
        index += 1;
    }
    #[expect(clippy::cast_possible_truncation, reason = "index is below 16")]
    let offset = (2 * index) as u32 + hollow;
    match char::from_u32(0xF5EE + offset) {
        Some(glyph) => glyph,
        None => marker_glyph(marker),
    }
}

const fn marker_glyph(marker: Marker) -> char {
    match marker {
        Marker::Commit => '●',
        Marker::Merge => '○',
        Marker::Stash => '⬚',
        Marker::Wip => '◌',
    }
}

/// The cell a lane's rail runs down: a lane is two cells wide.
#[must_use]
pub const fn lane_x(column: usize) -> usize {
    column * 2
}

/// Draws every node and every link to its parent, one row of cells per node, as wide as
/// the rightmost node's lane.
#[must_use]
pub fn rasterize(nodes: &[Node]) -> Vec<Vec<Cell>> {
    let lanes = nodes.iter().map(|node| node.column + 1).max().unwrap_or(0);
    let mut canvas = Canvas::new(nodes.len(), lane_x(lanes));
    for (row, node) in nodes.iter().enumerate() {
        for link in &node.links {
            let parent = &nodes[link.parent_row];
            canvas.link((row, node), (link.parent_row, parent), link);
        }
    }

    let mut rows: Vec<Vec<Cell>> = canvas
        .joints
        .iter()
        .map(|joints| {
            joints
                .iter()
                .map(|joint| Cell {
                    shape: if joint.pairs == 0 && joint.ends == 0 {
                        Shape::Empty
                    } else {
                        Shape::Lines {
                            pairs: joint.pairs,
                            ends: joint.ends,
                            solid: joint.solid,
                        }
                    },
                    color: joint.color,
                })
                .collect()
        })
        .collect();

    for (row, node) in nodes.iter().enumerate() {
        let joint = canvas.joints[row][lane_x(node.column)];
        rows[row][lane_x(node.column)] = Cell {
            shape: Shape::Node {
                marker: node.marker,
                edges: directions(joint.pairs) | joint.ends,
            },
            color: node.color,
        };
    }

    rows
}

#[cfg(test)]
mod tests;
