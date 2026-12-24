//! Draws the open diff in the graph's place, as the GUI's `HunkView.svelte` draws its
//! inline layout.

use ratatui::Frame;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use trunk_git::diff::{Hunk, Line as DiffLine, Origin};

use super::changed_file::file_line;
use super::fit::{fit, text_lines};
use super::regions::Regions;
use super::{GAP, selection};
use crate::app::{App, Focus, View};
use crate::diff::{FileDiff, text};
use crate::theme::{self, Mix};

/// The columns a tab advances to the next multiple of, as the GUI's `TAB_SIZE`.
const TAB_SIZE: usize = 4;

pub(super) fn draw(frame: &mut Frame<'_>, app: &mut App, regions: &Regions) {
    let width = usize::from(regions.graph_rows.width);
    let lines = match app.diff.read() {
        None => Vec::new(),
        Some(Ok(diff)) => diff_lines(diff, width),
        Some(Err(error)) => {
            let mut lines = text_lines(
                "Could not read the diff",
                width,
                Style::new().fg(theme::DANGER).add_modifier(Modifier::BOLD),
            );
            lines.extend(text_lines(
                &error.message,
                width,
                Style::new().fg(theme::TEXT_MUTED),
            ));
            lines
        }
    };

    let position = position(app);
    let room = width.saturating_sub(position.len());
    frame.render_widget(Paragraph::new(header(app, room)), regions.graph_header);
    frame.render_widget(
        Paragraph::new(Line::styled(position, Style::new().fg(theme::TEXT_SUBTLE)).right_aligned()),
        regions.graph_header,
    );

    let height = usize::from(regions.graph_rows.height);
    let full = app.diff.offset.min(lines.len().saturating_sub(height));
    app.diff.offset = View {
        offset: full,
        selected: app.diff.row(),
    }
    .offset_showing_selection(height);

    let cursor = Style::new().bg(selection(app, Focus::Diff));
    let shown: Vec<Line<'_>> = lines
        .into_iter()
        .enumerate()
        .skip(app.diff.offset)
        .take(height)
        .map(|(row, line)| {
            if row == app.diff.row() {
                line.style(cursor)
            } else {
                line
            }
        })
        .collect();
    frame.render_widget(Paragraph::new(shown), regions.graph_rows);
}

/// Which of the detail's files the diff is of, as ` 2/4 `, so stepping through them
/// shows where you are.
fn position(app: &App) -> String {
    let files = app.detail.files().len();
    if files == 0 {
        return String::new();
    }

    format!(" {}/{files} ", app.detail.file() + 1)
}

/// The pane's title, accented while it has the focus as the detail pane's is, then the
/// file the diff is of.
fn header(app: &App, width: usize) -> Line<'static> {
    let title = " DIFF";
    let colour = if app.focus() == Focus::Diff {
        theme::ACCENT
    } else {
        theme::TEXT_SUBTLE
    };
    let mut spans = vec![
        Span::styled(title, Style::new().fg(colour).add_modifier(Modifier::BOLD)),
        Span::raw(GAP),
    ];
    if let Some(listed) = app.detail.selected() {
        let room = width.saturating_sub(title.len() + GAP.len());
        spans.extend(file_line(listed.file, room).spans);
    }

    Line::from(spans)
}

fn diff_lines(diff: &FileDiff, width: usize) -> Vec<Line<'static>> {
    let muted = Style::new().fg(theme::TEXT_MUTED);
    if diff.binary {
        return vec![Line::styled(" Binary file", muted)];
    }
    if diff.hunks.is_empty() {
        return vec![Line::styled(" No changes", muted)];
    }

    let widths = Widths {
        gutter: gutter_width(&diff.hunks),
        row: width,
    };
    let mut lines = Vec::new();
    for hunk in &diff.hunks {
        lines.push(hunk_header(&text(&hunk.header), width));
        lines.extend(hunk.lines.iter().map(|line| diff_line(line, &widths)));
    }

    lines
}

/// The cells the widest line number takes.
fn gutter_width(hunks: &[Hunk]) -> usize {
    let widest = hunks
        .iter()
        .flat_map(|hunk| &hunk.lines)
        .flat_map(|line| [line.old_lineno, line.new_lineno])
        .flatten()
        .max()
        .unwrap_or(0);

    widest.to_string().len()
}

/// The hunk's `@@` line on the GUI's hunk toolbar: info at 6% over the raised surface,
/// its text info at 70% into the subtle text colour.
fn hunk_header(header: &str, width: usize) -> Line<'static> {
    let bar = Style::new()
        .bg(Mix {
            color: theme::INFO,
            base: theme::RAISED,
        }
        .at(6))
        .fg(Mix {
            color: theme::INFO,
            base: theme::TEXT_SUBTLE,
        }
        .at(70));

    Line::styled(fit(header, width), bar)
}

struct Widths {
    /// The cells each column of line numbers takes.
    gutter: usize,
    row: usize,
}

/// One line of a hunk: a rail coloured by its change, the old and new line numbers, then
/// its text, the whole row tinted for an added or deleted line.
fn diff_line(line: &DiffLine, widths: &Widths) -> Line<'static> {
    let (rail, tint): (Color, Option<Color>) = match line.origin {
        Origin::Add => (theme::SUCCESS, Some(theme::over_panel(theme::SUCCESS, 11))),
        Origin::Delete => (theme::DANGER, Some(theme::over_panel(theme::DANGER, 11))),
        Origin::Context | Origin::NoNewline => (theme::LINE, None),
    };
    let number = |number: Option<u32>| number.map_or_else(String::new, |n| n.to_string());
    let gutter = widths.gutter;
    let numbers = format!(
        " {:>gutter$} {:>gutter$}{GAP}",
        number(line.old_lineno),
        number(line.new_lineno)
    );
    let text_colour = if line.origin == Origin::NoNewline {
        theme::TEXT_MUTED
    } else {
        theme::TEXT_STRONG
    };
    let room = widths.row.saturating_sub(1 + numbers.len());

    let spans = vec![
        Span::styled("▎", Style::new().fg(rail)),
        Span::styled(numbers, Style::new().fg(theme::TEXT_MUTED)),
        Span::styled(
            fit(&expanded(&text(&line.content)), room),
            Style::new().fg(text_colour),
        ),
    ];
    let row = Line::from(spans);

    match tint {
        Some(tint) => row.style(Style::new().bg(tint)),
        None => row,
    }
}

/// `text` with each tab replaced by the spaces up to the next tab stop.
fn expanded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut column = 0;
    for character in text.chars() {
        if character == '\t' {
            let spaces = TAB_SIZE - column % TAB_SIZE;
            out.extend(std::iter::repeat_n(' ', spaces));
            column += spaces;
        } else {
            out.push(character);
            column += 1;
        }
    }

    out
}
