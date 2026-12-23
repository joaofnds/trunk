//! One terminal cell of the graph column, and the character it is drawn as.

use super::Marker;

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

pub(super) const UP: u8 = 1;
pub(super) const DOWN: u8 = 2;
pub(super) const LEFT: u8 = 4;
pub(super) const RIGHT: u8 = 8;

/// Two cell edges one line joins: straight through, or turning a corner.
pub(super) const UP_DOWN: u8 = 1;
pub(super) const LEFT_RIGHT: u8 = 2;
pub(super) const UP_LEFT: u8 = 4;
pub(super) const UP_RIGHT: u8 = 8;
pub(super) const DOWN_LEFT: u8 = 16;
pub(super) const DOWN_RIGHT: u8 = 32;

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

/// Every edge the lines in `pairs` reach.
pub(super) const fn directions(pairs: u8) -> u8 {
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

#[cfg(test)]
mod tests;
