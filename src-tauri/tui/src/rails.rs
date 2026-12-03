//! The graph column drawn in box-drawing characters: two terminal cells per lane, one
//! for the lane itself and one for the gap a horizontal run crosses.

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

/// One terminal cell of the graph column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub glyph: char,
    pub color: usize,
}

const UP: u8 = 1;
const DOWN: u8 = 2;
const LEFT: u8 = 4;
const RIGHT: u8 = 8;

/// The line segments meeting in one cell, before they become a glyph.
#[derive(Debug, Clone, Copy, Default)]
struct Joint {
    directions: u8,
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

    fn join(&mut self, row: usize, x: usize, directions: u8, link: &Link) {
        let joint = &mut self.joints[row][x];
        joint.directions |= directions;
        joint.color = link.color;
        joint.solid |= !link.dashed;
    }

    fn vertical(&mut self, x: usize, top: usize, bottom: usize, link: &Link) {
        debug_assert!(top <= bottom, "a parent's row is above its child's");
        for row in top..=bottom {
            let mut directions = 0;
            if row > top {
                directions |= UP;
            }
            if row < bottom {
                directions |= DOWN;
            }

            self.join(row, x, directions, link);
        }
    }

    fn horizontal(&mut self, row: usize, from_x: usize, to_x: usize, link: &Link) {
        let (left, right) = (from_x.min(to_x), from_x.max(to_x));
        for x in left..=right {
            let mut directions = 0;
            if x > left {
                directions |= LEFT;
            }
            if x < right {
                directions |= RIGHT;
            }

            self.join(row, x, directions, link);
        }
    }

    /// The GUI's three connection shapes: a straight run down one lane; a merge, which
    /// crosses its own row to the parent's lane and turns down it; and a fork, which runs
    /// down its own lane and turns across the parent's row.
    fn link(&mut self, child: (usize, &Node), parent: (usize, &Node), link: &Link) {
        let (child_row, child_node) = child;
        let (parent_row, parent_node) = parent;
        let child_x = lane_x(child_node.column);
        let parent_x = lane_x(parent_node.column);

        if child_x == parent_x {
            self.vertical(child_x, child_row, parent_row, link);
        } else if child_node.marker == Marker::Merge {
            self.horizontal(child_row, child_x, parent_x, link);
            self.vertical(parent_x, child_row, parent_row, link);
        } else {
            self.vertical(child_x, child_row, parent_row, link);
            self.horizontal(parent_row, child_x, parent_x, link);
        }
    }
}

/// A stash's link is dashed where it runs straight; a corner or a crossing has no
/// dashed form in the box-drawing set.
const fn glyph(directions: u8, solid: bool) -> char {
    const VERTICAL: u8 = UP | DOWN;
    const HORIZONTAL: u8 = LEFT | RIGHT;
    const UP_LEFT: u8 = UP | LEFT;
    const UP_RIGHT: u8 = UP | RIGHT;
    const DOWN_LEFT: u8 = DOWN | LEFT;
    const DOWN_RIGHT: u8 = DOWN | RIGHT;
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
        UP_LEFT => '╯',
        UP_RIGHT => '╰',
        DOWN_LEFT => '╮',
        DOWN_RIGHT => '╭',
        VERTICAL_LEFT => '┤',
        VERTICAL_RIGHT => '├',
        HORIZONTAL_UP => '┴',
        HORIZONTAL_DOWN => '┬',
        _ => '┼',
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
                    glyph: glyph(joint.directions, joint.solid),
                    color: joint.color,
                })
                .collect()
        })
        .collect();

    for (row, node) in nodes.iter().enumerate() {
        rows[row][lane_x(node.column)] = Cell {
            glyph: marker_glyph(node.marker),
            color: node.color,
        };
    }

    rows
}

#[cfg(test)]
mod tests {
    use super::{Cell, Link, Marker, Node, rasterize};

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
        rows.iter()
            .map(|row| {
                row.iter()
                    .map(|cell| cell.glyph)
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
}
