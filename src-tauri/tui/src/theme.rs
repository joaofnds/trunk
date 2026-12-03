//! The GUI's dark palette (`src/tokens.css` in the trunk repository), converted from
//! OKLCH to sRGB.

use ratatui::style::Color;

pub const PANEL: Color = Color::Rgb(0x03, 0x03, 0x04);
pub const RAISED: Color = Color::Rgb(0x0c, 0x0d, 0x0f);
pub const CHIP: Color = Color::Rgb(0x13, 0x14, 0x17);
pub const SELECTED: Color = Color::Rgb(0x18, 0x1b, 0x1f);
pub const LINE: Color = Color::Rgb(0x19, 0x1b, 0x1c);

pub const TEXT_STRONG: Color = Color::Rgb(0xf8, 0xf8, 0xfa);
pub const TEXT: Color = Color::Rgb(0xd0, 0xd1, 0xd3);
pub const TEXT_MUTED: Color = Color::Rgb(0xa6, 0xa8, 0xab);
pub const TEXT_SUBTLE: Color = Color::Rgb(0x9c, 0x9e, 0xa2);

pub const ACCENT: Color = Color::Rgb(0x51, 0xb9, 0xff);
pub const SUCCESS: Color = Color::Rgb(0x6f, 0xc0, 0x82);
pub const WARNING: Color = Color::Rgb(0xe7, 0xbf, 0x4a);
pub const DANGER: Color = Color::Rgb(0xff, 0x84, 0x7c);
pub const INFO: Color = Color::Rgb(0x61, 0xaf, 0xda);

const LANES: [(u8, u8, u8); 8] = [
    (0x49, 0xc1, 0xea),
    (0xf4, 0x97, 0x52),
    (0xf3, 0x8a, 0xbe),
    (0x9b, 0xab, 0xfd),
    (0x8f, 0xcb, 0x6d),
    (0x30, 0xc8, 0xcf),
    (0x4f, 0xcc, 0x92),
    (0xb9, 0xb0, 0xa3),
];

/// A lane past the eighth reuses one, as the GUI's `laneColor` does.
#[must_use]
pub const fn lane(index: usize) -> Color {
    let (r, g, b) = LANES[index % LANES.len()];
    Color::Rgb(r, g, b)
}

/// The lane's colour washed over the panel, for the inside of a ref pill.
#[must_use]
pub const fn lane_tint(index: usize) -> Color {
    let (r, g, b) = LANES[index % LANES.len()];
    Color::Rgb(r / 5, g / 5, b / 5)
}

/// The colour the GUI gives a conventional-commit type (`src/lib/commit-prefix.ts`).
#[must_use]
pub fn prefix(kind: &str) -> Color {
    match kind {
        "feat" | "perf" => SUCCESS,
        "fix" => WARNING,
        "revert" => DANGER,
        "docs" => INFO,
        "refactor" => lane(3),
        "refine" => lane(2),
        "test" => lane(5),
        "style" => lane(6),
        "chore" | "build" | "ci" => lane(1),
        unmapped => {
            const NEUTRAL_LANES: [usize; 5] = [3, 2, 5, 1, 6];
            let hash = unmapped.encode_utf16().fold(0_i32, |hash, unit| {
                hash.wrapping_mul(31).wrapping_add(i32::from(unit))
            });
            lane(NEUTRAL_LANES[hash.unsigned_abs() as usize % NEUTRAL_LANES.len()])
        }
    }
}
