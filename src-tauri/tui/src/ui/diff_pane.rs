//! Draws the open diff in the graph's place, as the GUI's `HunkView.svelte` draws its
//! inline layout.

use std::iter;
use std::ops::Range;

use ratatui::Frame;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use trunk_git::diff::{Hunk, Line as DiffLine, Origin};
use trunk_git::error::TrunkError;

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
    let position = position(app);
    let room = width.saturating_sub(position.len());
    frame.render_widget(Paragraph::new(header(app, room)), regions.graph_header);
    frame.render_widget(
        Paragraph::new(Line::styled(position, Style::new().fg(theme::TEXT_SUBTLE)).right_aligned()),
        regions.graph_header,
    );

    let body = Body::of(app.diff.read(), width);
    let height = usize::from(regions.graph_rows.height);
    let offset = View {
        offset: app.diff.offset.min(body.rows().saturating_sub(height)),
        selected: app.diff.row(),
    }
    .offset_showing_selection(height);

    let mut lines = body.lines(offset..offset + height, width);
    let cursor = Style::new().bg(selection(app, Focus::Diff));
    if let Some(selected) = app
        .diff
        .row()
        .checked_sub(offset)
        .and_then(|row| lines.get_mut(row))
    {
        *selected = std::mem::take(selected).style(cursor);
    }

    app.diff.offset = offset;
    frame.render_widget(Paragraph::new(lines), regions.graph_rows);
}

/// What the pane holds: the diff's rows, or a message in their place.
enum Body<'a> {
    Diff(&'a FileDiff),
    Message(Vec<Line<'static>>),
}

impl<'a> Body<'a> {
    fn of(read: Option<&'a Result<FileDiff, TrunkError>>, width: usize) -> Self {
        let note = |text| Self::Message(vec![Line::styled(text, theme::TEXT_MUTED)]);

        match read {
            None => Self::Message(Vec::new()),
            Some(Err(error)) => Self::Message(failure_lines(error, width)),
            Some(Ok(diff)) if diff.binary => note(" Binary file"),
            Some(Ok(diff)) if diff.hunks.is_empty() => note(" No changes"),
            Some(Ok(diff)) => Self::Diff(diff),
        }
    }

    fn rows(&self) -> usize {
        match self {
            Self::Diff(diff) => diff.rows(),
            Self::Message(lines) => lines.len(),
        }
    }

    /// The lines of the rows `shown`. A diff can hold tens of thousands, so no other row's
    /// is made.
    fn lines(self, shown: Range<usize>, width: usize) -> Vec<Line<'static>> {
        match self {
            Self::Diff(diff) => {
                let widths = Widths {
                    gutter: gutter_width(&diff.hunks),
                    row: width,
                };

                rows_of(diff)
                    .skip(shown.start)
                    .take(shown.len())
                    .map(|row| match row {
                        Row::Header(hunk) => hunk_header(&text(&hunk.header), width),
                        Row::Line(line) => diff_line(line, &widths),
                    })
                    .collect()
            }
            Self::Message(lines) => lines
                .into_iter()
                .skip(shown.start)
                .take(shown.len())
                .collect(),
        }
    }
}

/// A row the diff is drawn in.
enum Row<'a> {
    Header(&'a Hunk),
    Line(&'a DiffLine),
}

fn rows_of(diff: &FileDiff) -> impl Iterator<Item = Row<'_>> {
    diff.hunks
        .iter()
        .flat_map(|hunk| iter::once(Row::Header(hunk)).chain(hunk.lines.iter().map(Row::Line)))
}

fn failure_lines(error: &TrunkError, width: usize) -> Vec<Line<'static>> {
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
