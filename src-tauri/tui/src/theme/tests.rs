use ratatui::style::Color;
use serde::Deserialize;

use super::*;
use crate::gui_cases::assert_each;
use crate::gui_colors::{self, css_var, token};

macro_rules! palette {
    ($($name:ident: $colour:expr => $token:expr,)*) => {$(
        #[test]
        fn $name() {
            assert_eq!($colour, token($token));
        }
    )*};
}

palette! {
    the_panel_is_the_guis_surface: PANEL => "--color-surface",
    raised_is_the_guis_raised_surface: RAISED => "--color-surface-raised",
    a_chip_is_the_guis_chip_surface: CHIP => "--color-surface-chip",
    a_selected_row_is_the_guis: SELECTED => "--color-selected-row",
    a_rule_is_the_guis_border: LINE => "--color-border",
    strong_text_is_the_guis: TEXT_STRONG => "--color-text-strong",
    text_is_the_guis: TEXT => "--color-text",
    muted_text_is_the_guis: TEXT_MUTED => "--color-text-muted",
    subtle_text_is_the_guis: TEXT_SUBTLE => "--color-text-subtle",
    the_accent_is_the_guis: ACCENT => "--color-accent",
    success_is_the_guis: SUCCESS => "--color-success",
    warning_is_the_guis: WARNING => "--color-warning",
    danger_is_the_guis: DANGER => "--color-danger",
    info_is_the_guis: INFO => "--color-info",
}

#[test]
fn the_lanes_are_the_guis() {
    let lanes: Vec<Color> = (0..LANES.len()).map(lane).collect();

    assert_eq!(lanes, gui_colors::lanes());
}

#[test]
fn a_pill_is_its_lane_at_fourteen_percent_over_the_panel_as_in_the_gui() {
    // 0.14 * (0x49, 0xc1, 0xea) + 0.86 * (0x03, 0x03, 0x04), rounded.
    assert_eq!(lane_tint(0), Color::Rgb(0x0d, 0x1e, 0x24));
}

#[test]
fn a_status_badge_is_its_colour_at_six_percent_over_the_panel() {
    // 0.06 * (0x6f, 0xc0, 0x82) + 0.94 * (0x03, 0x03, 0x04), rounded.
    assert_eq!(over_panel(SUCCESS, 6), Color::Rgb(0x09, 0x0e, 0x0c));
}

#[derive(Deserialize)]
struct PrefixCases {
    tones: Vec<ToneCase>,
}

#[derive(Debug, Deserialize)]
struct ToneCase {
    prefix: String,
    tone: String,
}

#[test]
fn a_commit_type_is_painted_as_in_the_gui() {
    let PrefixCases { tones } = serde_json::from_str(include_str!(
        "../../../../src/lib/staging/commit-prefix-cases.json"
    ))
    .unwrap();

    assert_each(&tones, |case| (prefix(&case.prefix), css_var(&case.tone)));
}
