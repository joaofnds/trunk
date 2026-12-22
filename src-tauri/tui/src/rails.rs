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
mod tests {
    use super::{Cell, Glyphs, Link, Marker, Node, Shape, rasterize};
    use super::{DOWN_LEFT, DOWN_RIGHT, LEFT_RIGHT, UP_DOWN, UP_LEFT, UP_RIGHT};

    fn commit(column: usize, parents: &[usize]) -> Node {
        Node {
            column,
            color: column,
            marker: Marker::Commit,
            links: parents
                .iter()
                .map(|&parent_row| Link {
                    parent_row,
                    color: column,
                    dashed: false,
                })
                .collect(),
        }
    }

    fn picture(rows: &[Vec<Cell>]) -> Vec<String> {
        drawn(rows, Glyphs::Box)
    }

    fn drawn(rows: &[Vec<Cell>], glyphs: Glyphs) -> Vec<String> {
        rows.iter()
            .map(|row| {
                row.iter()
                    .map(|cell| cell.glyph(glyphs))
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
            })
            .collect()
    }

    #[test]
    fn a_parent_link_in_the_same_lane_fills_the_rows_between() {
        let nodes = [commit(0, &[2]), commit(1, &[]), commit(0, &[])];

        let rows = rasterize(&nodes);

        assert_eq!(picture(&rows), ["●", "│ ●", "●"]);
    }

    #[test]
    fn a_merge_crosses_its_own_row_and_a_fork_joins_on_its_parents_row() {
        let merge = Node {
            marker: Marker::Merge,
            ..commit(0, &[1, 2])
        };
        let nodes = [merge, commit(0, &[3]), commit(1, &[3]), commit(0, &[])];

        let rows = rasterize(&nodes);

        assert_eq!(picture(&rows), ["○─╮", "● │", "│ ●", "●─╯"]);
    }

    #[test]
    fn a_fork_to_the_right_turns_the_other_way() {
        let nodes = [commit(0, &[2]), commit(0, &[]), commit(1, &[])];

        let rows = rasterize(&nodes);

        assert_eq!(picture(&rows), ["●", "●", "╰─●"]);
    }

    #[test]
    fn a_merge_crossing_another_lane_joins_it() {
        let merge = Node {
            marker: Marker::Merge,
            ..commit(0, &[2, 4])
        };
        let nodes = [
            commit(1, &[3]),
            merge,
            commit(0, &[]),
            commit(1, &[]),
            commit(2, &[]),
        ];

        let rows = rasterize(&nodes);

        assert_eq!(picture(&rows), ["  ●", "○─┼─╮", "● │ │", "  ● │", "    ●"]);
    }

    #[test]
    fn a_stash_link_is_dashed() {
        let stash = Node {
            marker: Marker::Stash,
            links: vec![Link {
                parent_row: 2,
                color: 1,
                dashed: true,
            }],
            ..commit(1, &[])
        };
        let nodes = [stash, commit(0, &[2]), commit(0, &[])];

        let rows = rasterize(&nodes);

        assert_eq!(picture(&rows), ["  ⬚", "● ┊", "●┄╯"]);
    }

    // The branch drawing glyphs, U+F5D0 to U+F60D, as kitty's `decorations.c` and
    // Ghostty's `sprite/draw/branch.zig` draw them. A node reaches the cell edges its lines
    // leave by, so nodes in adjacent rows join.
    const FILLED_DOWN: &str = "\u{F5F6}";
    const FILLED_UP: &str = "\u{F5F8}";
    const FILLED_UP_DOWN: &str = "\u{F5FA}";
    const FILLED_UP_RIGHT: &str = "\u{F600}";
    const FILLED_LEFT: &str = "\u{F5F2}";
    const HOLLOW_RIGHT_DOWN: &str = "\u{F5FD}";
    /// A line straight down with a curve from the left edge into it below.
    const DOWN_THROUGH_WITH_LEFT_TURNING_DOWN: &str = "\u{F5DE}";

    #[test]
    fn with_branch_glyphs_commits_in_one_lane_join_across_rows() {
        let nodes = [commit(0, &[1]), commit(0, &[2]), commit(0, &[])];

        let rows = rasterize(&nodes);

        assert_eq!(
            drawn(&rows, Glyphs::Branch),
            [FILLED_DOWN, FILLED_UP_DOWN, FILLED_UP]
        );
    }

    #[test]
    fn with_branch_glyphs_a_merge_is_hollow_and_reaches_its_lines() {
        let merge = Node {
            marker: Marker::Merge,
            ..commit(0, &[1, 2])
        };
        let nodes = [merge, commit(0, &[3]), commit(1, &[3]), commit(0, &[])];

        let rows = rasterize(&nodes);

        assert_eq!(
            drawn(&rows, Glyphs::Branch),
            [
                format!("{HOLLOW_RIGHT_DOWN}─╮"),
                format!("{FILLED_UP_DOWN} │"),
                format!("│ {FILLED_UP_DOWN}"),
                format!("{FILLED_UP_RIGHT}─╯"),
            ]
        );
    }

    #[test]
    fn with_branch_glyphs_a_curve_into_a_lane_that_runs_on_keeps_both() {
        let merge = Node {
            marker: Marker::Merge,
            ..commit(0, &[2, 3])
        };
        let nodes = [commit(1, &[3]), merge, commit(0, &[]), commit(1, &[])];

        let rows = rasterize(&nodes);

        assert_eq!(
            drawn(&rows, Glyphs::Branch)[1],
            format!("{HOLLOW_RIGHT_DOWN}─{DOWN_THROUGH_WITH_LEFT_TURNING_DOWN}")
        );
    }

    #[test]
    fn with_branch_glyphs_a_merge_crossing_another_lane_crosses_it() {
        let merge = Node {
            marker: Marker::Merge,
            ..commit(0, &[2, 4])
        };
        let nodes = [
            commit(1, &[3]),
            merge,
            commit(0, &[]),
            commit(1, &[]),
            commit(2, &[]),
        ];

        let rows = rasterize(&nodes);

        assert_eq!(
            drawn(&rows, Glyphs::Branch)[1],
            format!("{HOLLOW_RIGHT_DOWN}─┼─╮")
        );
    }

    #[test]
    fn with_branch_glyphs_a_stash_keeps_its_own_marker_and_dashed_link() {
        let stash = Node {
            marker: Marker::Stash,
            links: vec![Link {
                parent_row: 2,
                color: 1,
                dashed: true,
            }],
            ..commit(1, &[])
        };
        let nodes = [stash, commit(0, &[2]), commit(0, &[])];

        let rows = rasterize(&nodes);

        assert_eq!(
            drawn(&rows, Glyphs::Branch),
            [
                "  ⬚".to_owned(),
                format!("{FILLED_DOWN} ┊"),
                format!("{FILLED_UP_RIGHT}┄╯"),
            ]
        );
    }

    #[test]
    fn a_node_joined_from_the_left_reaches_its_left_edge() {
        let rows = rasterize(&[commit(0, &[])]);

        let joined = rows[0][0].joined_from_left();

        assert_eq!(joined.glyph(Glyphs::Branch).to_string(), FILLED_LEFT);
        assert_eq!(joined.glyph(Glyphs::Box), '●');
    }

    /// Kitty's `decorations.c` builds U+F5DA to U+F5ED from a line and rounded corners, in
    /// this order. Its corners are named for where they sit in a box: `TOP_LEFT` is ╭.
    #[test]
    #[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
    fn each_combined_glyph_joins_the_edges_kitty_draws_it_with() {
        let kitty = [
            ("vline BOTTOM_LEFT", UP_DOWN | UP_RIGHT),
            ("vline TOP_LEFT", UP_DOWN | DOWN_RIGHT),
            ("BOTTOM_LEFT TOP_LEFT", UP_RIGHT | DOWN_RIGHT),
            ("vline BOTTOM_RIGHT", UP_DOWN | UP_LEFT),
            ("vline TOP_RIGHT", UP_DOWN | DOWN_LEFT),
            ("TOP_RIGHT BOTTOM_RIGHT", DOWN_LEFT | UP_LEFT),
            ("hline TOP_RIGHT", LEFT_RIGHT | DOWN_LEFT),
            ("hline TOP_LEFT", LEFT_RIGHT | DOWN_RIGHT),
            ("TOP_LEFT TOP_RIGHT", DOWN_RIGHT | DOWN_LEFT),
            ("hline BOTTOM_RIGHT", LEFT_RIGHT | UP_LEFT),
            ("hline BOTTOM_LEFT", LEFT_RIGHT | UP_RIGHT),
            ("BOTTOM_LEFT BOTTOM_RIGHT", UP_RIGHT | UP_LEFT),
            (
                "vline BOTTOM_LEFT BOTTOM_RIGHT",
                UP_DOWN | UP_RIGHT | UP_LEFT,
            ),
            ("vline TOP_LEFT TOP_RIGHT", UP_DOWN | DOWN_RIGHT | DOWN_LEFT),
            (
                "hline TOP_RIGHT BOTTOM_RIGHT",
                LEFT_RIGHT | DOWN_LEFT | UP_LEFT,
            ),
            (
                "hline BOTTOM_LEFT TOP_LEFT",
                LEFT_RIGHT | UP_RIGHT | DOWN_RIGHT,
            ),
            (
                "vline TOP_LEFT BOTTOM_RIGHT",
                UP_DOWN | DOWN_RIGHT | UP_LEFT,
            ),
            (
                "vline TOP_RIGHT BOTTOM_LEFT",
                UP_DOWN | DOWN_LEFT | UP_RIGHT,
            ),
            (
                "hline TOP_LEFT BOTTOM_RIGHT",
                LEFT_RIGHT | DOWN_RIGHT | UP_LEFT,
            ),
            (
                "hline TOP_RIGHT BOTTOM_LEFT",
                LEFT_RIGHT | DOWN_LEFT | UP_RIGHT,
            ),
        ];

        for (offset, (drawn_with, pairs)) in (0..).zip(kitty) {
            let cell = Cell {
                shape: Shape::Lines {
                    pairs,
                    ends: 0,
                    solid: true,
                },
                color: 0,
            };

            assert_eq!(
                cell.glyph(Glyphs::Branch),
                char::from_u32(0xF5DA + offset).unwrap(),
                "{drawn_with}"
            );
        }
    }

    /// Kitty and Ghostty order the dots by the edges their lines reach, filled then hollow.
    #[test]
    fn each_dot_reaches_the_edges_kitty_draws_it_with() {
        let kitty = [
            "", "R", "L", "LR", "D", "U", "UD", "RD", "LD", "RU", "LU", "UDR", "UDL", "LRD", "LRU",
            "UDLR",
        ];

        for (index, edges) in (0..).zip(kitty) {
            let mut rows = rasterize(&[commit(0, &[])]);
            let Shape::Node { edges: bits, .. } = &mut rows[0][0].shape else {
                unreachable!()
            };
            for (letter, bit) in [('U', 1), ('D', 2), ('L', 4), ('R', 8)] {
                if edges.contains(letter) {
                    *bits |= bit;
                }
            }
            let commit = rows[0][0];
            let merge = Cell {
                shape: match commit.shape {
                    Shape::Node { edges, .. } => Shape::Node {
                        marker: Marker::Merge,
                        edges,
                    },
                    other => other,
                },
                ..commit
            };

            let filled = char::from_u32(0xF5EE + 2 * index).unwrap();
            let hollow = char::from_u32(0xF5EF + 2 * index).unwrap();
            assert_eq!(commit.glyph(Glyphs::Branch), filled, "{edges}");
            assert_eq!(merge.glyph(Glyphs::Branch), hollow, "{edges}");
        }
    }
}
