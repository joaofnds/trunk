//! The GUI's dark palette, converted from the OKLCH of `src/tokens.css` to sRGB, each
//! translucent colour laid over the panel.

use ratatui::style::Color;

/// `--color-surface`, `--bg-1`.
pub(crate) const PANEL: Color = Color::Rgb(PANEL_RGB.0, PANEL_RGB.1, PANEL_RGB.2);
/// `--color-surface-raised`, `--bg-2`.
pub(crate) const RAISED: Color = Color::Rgb(0x07, 0x07, 0x09);
/// `--color-surface-chip`, `--bg-3`.
pub(crate) const CHIP: Color = Color::Rgb(0x0c, 0x0d, 0x0f);
pub(crate) const SELECTED: Color = Color::Rgb(0x18, 0x1b, 0x1f);
pub(crate) const LINE: Color = Color::Rgb(0x19, 0x1b, 0x1c);

pub(crate) const TEXT_STRONG: Color = Color::Rgb(0xf8, 0xf8, 0xfa);
pub(crate) const TEXT: Color = Color::Rgb(0xd0, 0xd1, 0xd3);
pub(crate) const TEXT_MUTED: Color = Color::Rgb(0xa6, 0xa8, 0xab);
pub(crate) const TEXT_SUBTLE: Color = Color::Rgb(0x9c, 0x9e, 0xa2);

pub(crate) const ACCENT: Color = Color::Rgb(0x51, 0xb9, 0xff);
pub(crate) const SUCCESS: Color = Color::Rgb(0x6f, 0xc0, 0x82);
pub(crate) const WARNING: Color = Color::Rgb(0xe7, 0xbf, 0x4a);
pub(crate) const DANGER: Color = Color::Rgb(0xff, 0x84, 0x7c);
pub(crate) const INFO: Color = Color::Rgb(0x61, 0xaf, 0xda);

pub(crate) const ADDED_LINE: Color = Color::Rgb(0x0b, 0x14, 0x10);
pub(crate) const DELETED_LINE: Color = Color::Rgb(0x1b, 0x10, 0x11);
pub(crate) const HUNK_HEADER: Color = Color::Rgb(0x0c, 0x0f, 0x13);
/// `--color-chip-accent-bg`.
pub(crate) const ACCENT_CHIP: Color = Color::Rgb(0x0c, 0x19, 0x22);

const PANEL_RGB: (u8, u8, u8) = (0x03, 0x03, 0x04);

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

#[must_use]
pub(crate) const fn lane(index: usize) -> Color {
    let (r, g, b) = LANES[index % LANES.len()];
    Color::Rgb(r, g, b)
}

/// The lane's colour at the GUI pill's `fill-opacity` of 0.14 over the panel, for the
/// inside of a ref pill.
#[must_use]
pub(crate) const fn lane_tint(index: usize) -> Color {
    over_panel(lane(index), 14)
}

/// The GUI's status badge, its letter's colour at 6% behind the letter.
#[must_use]
pub(crate) const fn badge_tint(color: Color) -> Color {
    over_panel(color, 6)
}

const fn over_panel(color: Color, percent: u16) -> Color {
    let Color::Rgb(r, g, b) = color else {
        return color;
    };

    Color::Rgb(
        Channel {
            color: r,
            base: PANEL_RGB.0,
        }
        .at(percent),
        Channel {
            color: g,
            base: PANEL_RGB.1,
        }
        .at(percent),
        Channel {
            color: b,
            base: PANEL_RGB.2,
        }
        .at(percent),
    )
}

struct Channel {
    color: u8,
    base: u8,
}

impl Channel {
    const fn at(self, percent: u16) -> u8 {
        let mixed = (percent * self.color as u16 + (100 - percent) * self.base as u16 + 50) / 100;
        #[expect(clippy::cast_possible_truncation, reason = "a mix of two u8 values")]
        let mixed = mixed as u8;

        mixed
    }
}

/// As in `src/lib/staging/commit-prefix.ts`.
#[must_use]
pub(crate) fn prefix(kind: &str) -> Color {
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

#[cfg(test)]
mod tests;
