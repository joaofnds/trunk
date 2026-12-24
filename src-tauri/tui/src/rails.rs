//! The graph column drawn in terminal cells: two per lane, one for the lane itself and
//! one for the gap a horizontal run crosses.

mod canvas;
mod cell;

pub use cell::{Cell, Glyphs, Shape};

use canvas::{Canvas, Ends, Point};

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

/// Draws every node and every link to its parent, one row of cells per node, as wide as
/// the rightmost node's lane.
#[must_use]
pub fn rasterize(nodes: &[Node]) -> Vec<Vec<Cell>> {
    let lanes = nodes.iter().map(|node| node.column + 1).max().unwrap_or(0);
    let mut canvas = Canvas::new(lane_x(lanes), nodes.len());
    for (row, node) in nodes.iter().enumerate() {
        for link in &node.links {
            let parent = &nodes[link.parent_row];
            let ends = Ends {
                child: (row, node),
                parent: (link.parent_row, parent),
            };
            canvas.link(&ends, link);
        }
    }

    nodes
        .iter()
        .enumerate()
        .map(|(row, node)| {
            let x = lane_x(node.column);
            let mut cells = canvas.lines(row);
            cells[x] = Cell {
                shape: Shape::Node {
                    marker: node.marker,
                    edges: canvas.edges(Point { row, x }),
                },
                color: node.color,
            };

            cells
        })
        .collect()
}

/// The cell a lane's rail runs down: a lane is two cells wide.
#[must_use]
pub const fn lane_x(column: usize) -> usize {
    column * 2
}

#[cfg(test)]
mod tests;
