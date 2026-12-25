use std::time::Duration;

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::app::App;
use crate::clock::Minute;
use crate::keymap;
use crate::ui::draw;

pub(crate) const NOW: Duration = Duration::from_hours(500_000);

/// Each screen row as the symbols of its cells, left to right.
pub(crate) fn cells(app: &mut App, width: u16, height: u16) -> Vec<Vec<String>> {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal
        .draw(|frame| draw(frame, app, Minute::of(NOW)))
        .unwrap();

    let buffer = terminal.backend().buffer();
    (0..height)
        .map(|y| {
            (0..width)
                .map(|x| buffer[(x, y)].symbol().to_owned())
                .collect()
        })
        .collect()
}

pub(crate) fn screen(app: &mut App, width: u16, height: u16) -> Vec<String> {
    cells(app, width, height)
        .into_iter()
        .map(|row| row.concat())
        .collect()
}

pub(crate) fn line_with<'a>(screen: &'a [String], text: &str) -> &'a str {
    screen
        .iter()
        .find(|line| line.contains(text))
        .unwrap_or_else(|| panic!("no line holds {text:?} in\n{}", screen.join("\n")))
}

/// Presses `keys` on `app`, as [`crate::keyboard::parse`] reads them.
pub(crate) fn typed(app: &mut App, keys: &str) {
    for key in crate::keyboard::parse(keys) {
        keymap::press(app, key, Rect::new(0, 0, 132, 12));
    }
}

/// The style of the cell where `text` starts on the screen.
pub(crate) fn style_of(app: &mut App, text: &str) -> Style {
    let mut terminal = Terminal::new(TestBackend::new(132, 30)).unwrap();
    terminal
        .draw(|frame| draw(frame, app, Minute::of(NOW)))
        .unwrap();
    let buffer = terminal.backend().buffer();

    let cells = buffer.content();
    let width = usize::from(buffer.area.width);
    let wanted: Vec<String> = text.chars().map(String::from).collect();
    let start = (0..cells.len())
        .find(|&at| {
            at % width + wanted.len() <= width
                && (wanted.iter().enumerate()).all(|(i, c)| cells[at + i].symbol() == c)
        })
        .unwrap_or_else(|| panic!("{text:?} is not on the screen"));

    cells[start].style()
}

/// The graph pane's columns of a 132-cell screen.
pub(crate) fn graph_pane(app: &mut App, height: u16) -> Vec<String> {
    cells(app, 132, height)
        .into_iter()
        .map(|row| row[33..91].concat())
        .collect()
}
