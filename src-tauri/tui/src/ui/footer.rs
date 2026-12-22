//! The bottom line: the keys worth knowing in the focused pane, a notice or the search
//! being typed, with how many commits there are at its end.

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::GAP;
use super::fit::{cells, tail, truncate};
use super::keys::{self, named, plain};
use crate::app::{App, Focus, NOT_FOLLOWING};
use crate::staging::{Part, Staging};
use crate::theme;

/// What follows each hint.
const SPACING: &str = "   ";

/// What the footer shows before the query of a search being typed.
const PROMPT: &str = "/";

pub(super) fn draw(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let words = Style::new().fg(theme::TEXT_SUBTLE);
    let noun = if app.graph.commit_count() == 1 {
        "commit"
    } else {
        "commits"
    };
    let mut status = Vec::new();
    if app.not_following() {
        status.push(Span::styled(NOT_FOLLOWING, Style::new().fg(theme::WARNING)));
        status.push(Span::raw(GAP));
    }
    status.push(Span::styled(
        format!("{} {noun} ", app.graph.commit_count()),
        words,
    ));
    let status = Line::from(status).right_aligned();
    // What shows on the left ends a gap's width short of the status.
    let room = usize::from(area.width).saturating_sub(status.width() + GAP.len());

    let mut spans = vec![Span::raw(" ")];
    match (app.prompt(), app.notice()) {
        (Some(query), _) => {
            let shown = tail(query, room.saturating_sub(PROMPT.len() + 1));
            let typed = u16::try_from(1 + PROMPT.len() + cells(shown)).unwrap_or(area.width);
            spans.push(Span::styled(
                format!("{PROMPT}{shown}"),
                Style::new().fg(theme::TEXT_STRONG),
            ));
            frame.set_cursor_position((area.x + typed, area.y));
        }
        (None, Some(notice)) => spans.push(Span::styled(
            truncate(&notice.to_string(), room.saturating_sub(1)),
            Style::new().fg(theme::WARNING),
        )),
        (None, None) => spans.extend(hint_spans(&hints(app), room, words)),
    }

    let bar = Style::new().bg(theme::RAISED);
    frame.render_widget(Paragraph::new(Line::from(spans)).style(bar), area);
    frame.render_widget(Paragraph::new(status), area);
}

/// The `hints`, each shown whole, as many as end within `room` cells of the footer's
/// start.
fn hint_spans(hints: &[Hint], room: usize, words: Style) -> Vec<Span<'static>> {
    let key = Style::new()
        .fg(theme::TEXT_MUTED)
        .add_modifier(Modifier::BOLD);

    let mut spans = Vec::new();
    let mut used = 1;
    for &(keys, meaning) in hints {
        let keys = keys::spelt(keys);
        let end = used + cells(&keys) + 1 + cells(meaning);
        if end > room {
            break;
        }
        spans.push(Span::styled(keys, key));
        spans.push(Span::styled(format!(" {meaning}{SPACING}"), words));
        used = end + SPACING.len();
    }

    spans
}

/// A key and what it does.
type Hint = (&'static [KeyEvent], &'static str);

const HELP: &[KeyEvent] = &[plain('?')];
const MOVE: &[KeyEvent] = &[plain('j'), plain('k')];
const OPEN: &[KeyEvent] = &[named(KeyCode::Enter)];
const BACK: &[KeyEvent] = &[named(KeyCode::Esc)];
const FIND: &[KeyEvent] = &[plain('/')];
const MATCHES: &[KeyEvent] = &[plain('n'), plain('N')];
const PANES: &[KeyEvent] = &[plain('h'), plain('l')];
const HIDE: &[KeyEvent] = &[plain('['), plain(']')];
const CLOSE: &[KeyEvent] = &[plain('q')];
const FILES: &[KeyEvent] = &[plain('J'), plain('K')];
const HUNKS: &[KeyEvent] = &[plain('}'), plain('{')];
const EDIT: &[KeyEvent] = &[plain('e')];
const STAGE: &[KeyEvent] = &[plain('s')];
const UNSTAGE: &[KeyEvent] = &[plain('u')];

/// The keys worth knowing in the focused pane, most needed first, since a narrow footer
/// keeps only the first. `?` lists them all.
pub(super) fn hints(app: &App) -> Vec<Hint> {
    match app.focus() {
        Focus::Graph => [
            (HELP, "keys"),
            (MOVE, "move"),
            (OPEN, "files"),
            (FIND, "find"),
        ]
        .into_iter()
        .chain(app.searched().then_some((MATCHES, "next")))
        .chain([(PANES, "pane"), (HIDE, "hide"), (CLOSE, "quit")])
        .collect(),
        Focus::Sidebar => vec![
            (HELP, "keys"),
            (MOVE, "move"),
            (OPEN, "show"),
            (BACK, "back"),
            (PANES, "pane"),
        ],
        Focus::Detail => [(HELP, "keys"), (MOVE, "file"), (OPEN, "diff")]
            .into_iter()
            .chain(staging_hint(app.staging_offered()))
            .chain([(EDIT, "edit"), (BACK, "back"), (PANES, "pane")])
            .collect(),
        Focus::Diff => [
            (HELP, "keys"),
            (MOVE, "move"),
            (FILES, "file"),
            (HUNKS, "hunk"),
        ]
        .into_iter()
        .chain(staging_hint(app.staging_offered()))
        .chain([(EDIT, "edit"), (BACK, "back")])
        .collect(),
    }
}

/// The key that does `staging`, when there is one to do.
fn staging_hint(staging: Option<Staging>) -> Option<Hint> {
    match staging? {
        Staging::Stage(Part::File(_)) => Some((STAGE, "stage")),
        Staging::Unstage(Part::File(_)) => Some((UNSTAGE, "unstage")),
        Staging::Stage(Part::Hunk(..)) => Some((STAGE, "stage hunk")),
        Staging::Unstage(Part::Hunk(..)) => Some((UNSTAGE, "unstage hunk")),
    }
}
