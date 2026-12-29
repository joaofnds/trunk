use crate::rails::cell::{Cell, Glyphs, Shape};

pub(super) fn glyph(shape: Shape) -> char {
    Cell { shape, color: 0 }.glyph(Glyphs::Branch)
}
