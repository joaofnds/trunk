use crate::rails::cell::{Cell, Glyphs, Shape};

pub(super) const fn glyph(shape: Shape) -> char {
    Cell { shape, color: 0 }.glyph(Glyphs::Branch)
}
