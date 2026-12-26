use ratatui::style::{Color, Style};

use crate::app::App;
use crate::theme;
use crate::theme::Mix;
use crate::ui::tests::drawing::drawn;

pub(super) fn hunk_header_colour() -> Color {
    let mix = Mix {
        color: theme::INFO,
        base: theme::RAISED,
    };

    mix.at(6)
}

pub(super) fn style_at_the_graph_panes_edge(app: &mut App, text: &str) -> Style {
    let buffer = drawn(app, 132, 12);

    let row = (0..12)
        .find(|&y| {
            let line: String = (0..132).map(|x| buffer[(x, y)].symbol()).collect();
            line.contains(text)
        })
        .unwrap_or_else(|| panic!("{text:?} is not on the screen"));
    buffer[(90, row)].style()
}
