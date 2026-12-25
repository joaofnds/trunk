mod canvas;
mod cell;

pub use cell::{Cell, Glyphs, Shape};

use canvas::{Canvas, Ends, Point};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marker {
    Commit,
    Merge,
    Stash,
    Wip,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub parent_row: usize,
    pub color: usize,
    pub dashed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub column: usize,
    pub color: usize,
    pub marker: Marker,
    pub links: Vec<Link>,
}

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

#[must_use]
pub const fn lane_x(column: usize) -> usize {
    column * 2
}

#[cfg(test)]
mod tests;
