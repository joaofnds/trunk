use ratatui::style::Color;

use super::{SUCCESS, lane_tint, over_panel};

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
