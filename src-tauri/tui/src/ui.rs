//! Draws the app: tab bar, sidebar, graph pane or diff, detail pane, key hints, and the
//! list of every key over them when it is open.

mod changed_file;
mod detail_pane;
mod diff_pane;
mod fit;
mod footer;
mod graph_columns;
mod graph_pane;
mod keys;
mod regions;
mod sidebar;

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

use crate::app::{App, Focus};
use crate::theme;
use regions::Regions;

/// What stands between two columns or two facts on a line.
const GAP: &str = "  ";

/// How many rows a page is in `app`'s focused pane on a screen of `area`: the rows it
/// shows.
#[must_use]
pub fn page(area: Rect, app: &App) -> usize {
    let regions = Regions::of(area, app);
    let pane = match app.focus() {
        Focus::Sidebar => regions.sidebar,
        Focus::Graph | Focus::Diff => regions.graph_rows,
        Focus::Detail => regions.detail_rows,
    };

    usize::from(pane.height)
}

/// Draws `app`, dating commits relative to `now_minute` (minutes since the epoch).
pub fn draw(frame: &mut Frame<'_>, app: &mut App, now_minute: i64) {
    let area = frame.area();
    frame.render_widget(Block::new().style(Style::new().bg(theme::PANEL)), area);
    let regions = Regions::of(area, app);

    draw_tabs(frame, app, regions.tabs);
    if app.sidebar_shown() {
        sidebar::draw(frame, app, regions.sidebar);
        draw_divider(frame, regions.divider);
    }
    if app.diff_shown() {
        diff_pane::draw(frame, app, &regions);
    } else {
        graph_pane::draw(frame, app, &regions, now_minute);
    }
    if app.detail_shown() {
        draw_divider(frame, regions.detail_divider);
        detail_pane::draw(frame, app, &regions);
    }
    footer::draw(frame, app, regions.hints);
    if app.help_shown() {
        keys::draw(frame, area);
    }
}

fn draw_tabs(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let tab = Style::new().bg(theme::RAISED);
    let left = Line::from(vec![
        Span::styled(" ● ", tab.fg(theme::ACCENT)),
        Span::styled(
            format!("{} ", app.repo_name()),
            tab.fg(theme::TEXT_STRONG).add_modifier(Modifier::BOLD),
        ),
    ]);
    let right = Line::from(vec![
        Span::styled("on ", Style::new().fg(theme::TEXT_SUBTLE)),
        Span::styled(
            format!(" {} ", app.head()),
            Style::new()
                .fg(theme::ACCENT)
                .bg(theme::lane_tint(0))
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
    ])
    .right_aligned();

    frame.render_widget(Paragraph::new(left), area);
    frame.render_widget(Paragraph::new(right), area);
}

fn draw_divider(frame: &mut Frame<'_>, area: Rect) {
    let lines: Vec<Line<'_>> = (0..area.height)
        .map(|_| Line::styled("│", Style::new().fg(theme::LINE)))
        .collect();

    frame.render_widget(Paragraph::new(lines), area);
}

/// The selected line's background in `pane`: strong while it has the focus, and in the
/// files while the selected file's diff has it, since that is the file being read.
const fn selection(focus: Focus, pane: Focus) -> Color {
    if matches!(
        (focus, pane),
        (Focus::Graph, Focus::Graph)
            | (Focus::Sidebar, Focus::Sidebar)
            | (Focus::Detail | Focus::Diff, Focus::Detail)
            | (Focus::Diff, Focus::Diff)
    ) {
        theme::SELECTED
    } else {
        theme::RAISED
    }
}

/// The first row to show so that `selected` is in view, moving `offset` no further than
/// that needs.
const fn scrolled(offset: usize, selected: usize, height: usize) -> usize {
    if selected < offset {
        selected
    } else if height > 0 && selected >= offset + height {
        selected + 1 - height
    } else {
        offset
    }
}

#[cfg(test)]
mod tests;
