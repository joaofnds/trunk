//! Draws the sidebar: the branches, remotes, tags and stashes, by section.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::fit::{cells, fit};
use super::selection;
use crate::app::{App, Entry, Focus, Section, View};
use crate::theme;

pub(super) fn draw(frame: &mut Frame<'_>, app: &mut App, area: Rect) {
    let height = usize::from(area.height);
    app.sidebar.offset = View {
        offset: app.sidebar.offset,
        selected: app.sidebar.row(),
    }
    .offset_showing_selection(height);
    let width = usize::from(area.width);

    let lines: Vec<Line<'_>> = app
        .sidebar
        .entries()
        .iter()
        .enumerate()
        .skip(app.sidebar.offset)
        .take(height)
        .map(|(index, entry)| {
            let line = entry_line(entry, width);
            if index == app.sidebar.row() {
                line.style(Style::new().bg(selection(app, Focus::Sidebar)))
            } else {
                line
            }
        })
        .collect();

    frame.render_widget(Paragraph::new(lines), area);
}

fn entry_line(entry: &Entry, width: usize) -> Line<'static> {
    match entry {
        Entry::Gap => Line::raw(""),
        Entry::Heading { section, count } => {
            let title = match section {
                Section::Local => "LOCAL",
                Section::Remote => "REMOTE",
                Section::Tags => "TAGS",
                Section::Stashes => "STASHES",
            };
            Line::styled(
                fit(&format!(" ▾ {title} ({count})"), width),
                Style::new()
                    .fg(theme::TEXT_SUBTLE)
                    .add_modifier(Modifier::BOLD),
            )
        }
        Entry::Remote(remote) => Line::styled(
            fit(
                &format!("   ◦ {}", remote.as_deref().unwrap_or("unknown")),
                width,
            ),
            Style::new().fg(theme::TEXT_MUTED),
        ),
        Entry::Ref {
            section,
            label,
            is_head,
            ahead,
            behind,
            ..
        } => ref_line(*section, label, *is_head, (*ahead, *behind), width),
    }
}

/// A ref's sidebar line: its icon, its name cut to fit, how far it is ahead of and behind
/// its upstream, and the HEAD badge on the checked-out branch. A remote branch sits one
/// step in, under its remote.
fn ref_line(
    section: Section,
    label: &str,
    is_head: bool,
    (ahead, behind): (usize, usize),
    width: usize,
) -> Line<'static> {
    let (indent, icon) = match section {
        Section::Local => ("   ", "•"),
        Section::Remote => ("     ", "•"),
        Section::Tags => ("   ", "◇"),
        Section::Stashes => ("   ", "≡"),
    };
    let (icon_style, name_style) = if is_head {
        (
            Style::new().fg(theme::ACCENT),
            Style::new()
                .fg(theme::TEXT_STRONG)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        (
            Style::new().fg(theme::TEXT_SUBTLE),
            Style::new().fg(theme::TEXT),
        )
    };

    let mut suffix = Vec::new();
    if ahead > 0 {
        suffix.push(Span::styled(
            format!(" ↑{ahead}"),
            Style::new().fg(theme::SUCCESS),
        ));
    }
    if behind > 0 {
        suffix.push(Span::styled(
            format!(" ↓{behind}"),
            Style::new().fg(theme::WARNING),
        ));
    }
    if is_head {
        suffix.push(Span::styled(
            " HEAD ",
            Style::new().fg(theme::ACCENT).add_modifier(Modifier::BOLD),
        ));
    }

    let prefix = format!("{indent}{icon} ");
    let suffix_width: usize = suffix.iter().map(|span| cells(&span.content)).sum();
    let margin = 1;
    let name_width = width.saturating_sub(cells(&prefix) + suffix_width + margin);

    let mut spans = vec![
        Span::styled(prefix, icon_style),
        Span::styled(fit(label, name_width), name_style),
    ];
    spans.extend(suffix);

    Line::from(spans)
}
