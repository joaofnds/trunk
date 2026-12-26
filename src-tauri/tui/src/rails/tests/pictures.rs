use crate::rails::{Cell, Glyphs};

pub(super) fn picture(rows: &[Vec<Cell>]) -> Vec<String> {
    drawn(rows, Glyphs::Box)
}

pub(super) fn drawn(rows: &[Vec<Cell>], glyphs: Glyphs) -> Vec<String> {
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
