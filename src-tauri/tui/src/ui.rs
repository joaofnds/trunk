//! Draws the app: tab bar, sidebar, graph pane or diff, detail pane, key hints, and the
//! list of every key over them when it is open.

use ratatui::Frame;
use ratatui::buffer::CellWidth;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Margin, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use trunk_git::types::{GraphCommit, RefLabel, RefType};
use unicode_segmentation::UnicodeSegmentation;

use crate::app::{App, Entry, Focus, NOT_FOLLOWING, Row, Section};
use crate::detail::{ChangedFile, Changes, Commit, Detail, Group, Status, Uncommitted};
use crate::rails::{self, Cell, Glyphs};
use crate::staging::{Part, Staging};
use crate::{labels, theme};

mod diff_pane;
mod keys;

use keys::{named, plain};

const WIDE_TERMINAL: u16 = 120;
const WIDE_SIDEBAR: u16 = 32;
const NARROW_SIDEBAR: u16 = 24;
/// The detail pane's cells beside its divider.
const WIDE_DETAIL: u16 = 39;
const NARROW_DETAIL: u16 = 29;
const REF_WIDTH: usize = 18;
const AUTHOR_WIDTH: usize = 22;
const BADGE_WIDTH: usize = 4;
/// The least of a name worth showing beside the initials: " Abc…", the room the GUI's
/// `authorShowsName` asks for.
const NAME_FLOOR: usize = 5;
const DATE_WIDTH: usize = 9;
/// A short hash, as the GUI sizes its SHA column to `0000000`.
const SHA_WIDTH: usize = 7;
const MESSAGE_FLOOR: usize = 24;
const GAP: &str = "  ";

/// Where each part of the screen goes in `area`.
struct Regions {
    tabs: Rect,
    sidebar: Rect,
    divider: Rect,
    graph: Rect,
    graph_header: Rect,
    graph_rows: Rect,
    detail_divider: Rect,
    detail_header: Rect,
    detail_rows: Rect,
    hints: Rect,
}

impl Regions {
    fn of(area: Rect, app: &App) -> Self {
        let (sidebar_shown, detail_shown) = (app.sidebar_shown(), app.detail_shown());
        let [tabs, body, hints] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .areas(area);
        let sidebar_width = if !sidebar_shown {
            0
        } else if area.width >= WIDE_TERMINAL {
            WIDE_SIDEBAR
        } else {
            NARROW_SIDEBAR
        };
        let detail_width = if !detail_shown {
            0
        } else if area.width >= WIDE_TERMINAL {
            WIDE_DETAIL
        } else {
            NARROW_DETAIL
        };
        // The graph's last column stops a cell short of the detail pane's divider, as the
        // sidebar's text stops short of its own.
        let [sidebar, divider, graph, _, detail_divider, detail] = Layout::horizontal([
            Constraint::Length(sidebar_width),
            Constraint::Length(u16::from(sidebar_shown)),
            Constraint::Min(0),
            Constraint::Length(u16::from(detail_shown)),
            Constraint::Length(u16::from(detail_shown)),
            Constraint::Length(detail_width),
        ])
        .areas(body);
        let [graph_header, graph_rows] =
            Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(graph);
        // One cell of margin either side of the text, as the GUI pads its panel.
        let detail = detail.inner(Margin::new(1, 0));
        let [detail_header, detail_rows] =
            Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(detail);

        Self {
            tabs,
            sidebar,
            divider,
            graph,
            graph_header,
            graph_rows,
            detail_divider,
            detail_header,
            detail_rows,
            hints,
        }
    }
}

/// How many rows a page is in `app`'s focused pane on a screen of `area`: the rows it
/// shows.
#[must_use]
pub fn page(area: Rect, app: &App) -> usize {
    let regions = Regions::of(area, app);
    let pane = match app.focus {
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
        draw_sidebar(frame, app, regions.sidebar);
        draw_divider(frame, regions.divider);
    }
    if app.diff_shown() {
        diff_pane::draw(frame, app, &regions);
    } else {
        draw_graph(frame, app, &regions, now_minute);
    }
    if app.detail_shown() {
        draw_divider(frame, regions.detail_divider);
        draw_detail(frame, app, &regions);
    }
    draw_hints(frame, app, regions.hints);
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

/// What follows each hint.
const SPACING: &str = "   ";

/// What the footer shows before the query of a search being typed.
const PROMPT: &str = "/";

fn draw_hints(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let words = Style::new().fg(theme::TEXT_SUBTLE);
    let noun = if app.commit_count() == 1 {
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
        format!("{} {noun} ", app.commit_count()),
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
fn hints(app: &App) -> Vec<Hint> {
    match app.focus {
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

fn draw_sidebar(frame: &mut Frame<'_>, app: &mut App, area: Rect) {
    let height = usize::from(area.height);
    app.sidebar_offset = scrolled(app.sidebar_offset, app.sidebar_row, height);
    let width = usize::from(area.width);

    let lines: Vec<Line<'_>> = app
        .sidebar()
        .iter()
        .enumerate()
        .skip(app.sidebar_offset)
        .take(height)
        .map(|(index, entry)| {
            let line = sidebar_line(entry, width);
            if index == app.sidebar_row {
                line.style(Style::new().bg(selection(app.focus, Focus::Sidebar)))
            } else {
                line
            }
        })
        .collect();

    frame.render_widget(Paragraph::new(lines), area);
}

fn sidebar_line(entry: &Entry, width: usize) -> Line<'static> {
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
            fit(&format!("   ◦ {remote}"), width),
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

fn draw_graph(frame: &mut Frame<'_>, app: &mut App, regions: &Regions, now_minute: i64) {
    let (area, header, rows) = (regions.graph, regions.graph_header, regions.graph_rows);
    let height = usize::from(rows.height);
    app.graph_offset = scrolled(app.graph_offset, app.graph_row, height);

    let rails_width = app.rails_width().max("GRAPH".len());
    let columns = Columns::sized(usize::from(area.width), rails_width);

    frame.render_widget(Paragraph::new(header_line(&columns)), header);

    let lines: Vec<Line<'_>> = (app.graph_offset..app.row_count())
        .take(height)
        .map(|index| {
            let line = graph_line(
                app.row(index),
                (app.rails(index), app.glyphs),
                &columns,
                now_minute,
            );
            if index == app.graph_row {
                line.style(Style::new().bg(selection(app.focus, Focus::Graph)))
            } else {
                line
            }
        })
        .collect();

    frame.render_widget(Paragraph::new(lines), rows);
}

/// The graph pane's column widths. A `None` date or SHA is a hidden column.
#[derive(Clone, Copy)]
struct Columns {
    rails: usize,
    message: usize,
    author: usize,
    date: Option<usize>,
    sha: Option<usize>,
}

impl Columns {
    /// Widths for a pane `pane` cells wide whose rails take `rails` cells. The message
    /// keeps `MESSAGE_FLOOR` while the author narrows toward its initials, as the GUI's
    /// `shareBudget` narrows Author to leave Message its fit, and shows no name when only
    /// a sliver of one would fit. When even the initials leave the message too little,
    /// the SHA and then the date are dropped, before the message shrinks.
    fn sized(pane: usize, rails: usize) -> Self {
        let candidates = [
            (Some(DATE_WIDTH), Some(SHA_WIDTH)),
            (Some(DATE_WIDTH), None),
            (None, None),
        ];
        let sized = candidates.map(|(date, sha)| {
            let mut columns = Self {
                rails,
                message: 0,
                author: 0,
                date,
                sha,
            };
            let others = REF_WIDTH + 2 * GAP.len() + rails + columns.trailing();
            let room = pane.saturating_sub(others + MESSAGE_FLOOR);
            columns.author = if room >= BADGE_WIDTH + NAME_FLOOR {
                room.min(AUTHOR_WIDTH)
            } else {
                BADGE_WIDTH
            };
            columns.message = pane.saturating_sub(others + columns.author);
            columns
        });
        let [.., narrowest] = sized;

        sized
            .into_iter()
            .find(|columns| columns.message >= MESSAGE_FLOOR)
            .unwrap_or(narrowest)
    }

    /// The cells right of the message: the author, the date and the SHA, with their gaps.
    fn trailing(&self) -> usize {
        [Some(self.author), self.date, self.sha]
            .into_iter()
            .flatten()
            .map(|width| GAP.len() + width)
            .sum()
    }
}

fn header_line(columns: &Columns) -> Line<'static> {
    let mut titles = vec![
        fit(" BRANCH/TAG", REF_WIDTH),
        fit("GRAPH", columns.rails),
        fit("MESSAGE", columns.message),
        fit(
            if columns.author < "AUTHOR".len() {
                "BY"
            } else {
                "AUTHOR"
            },
            columns.author,
        ),
    ];
    if let Some(width) = columns.date {
        titles.push(fit("DATE", width));
    }
    if let Some(width) = columns.sha {
        titles.push(fit("SHA", width));
    }
    let text = titles.join(GAP);

    Line::styled(
        text,
        Style::new()
            .fg(theme::TEXT_SUBTLE)
            .add_modifier(Modifier::BOLD),
    )
}

fn graph_line(
    row: Row<'_>,
    rails: (&[Cell], Glyphs),
    columns: &Columns,
    now_minute: i64,
) -> Line<'static> {
    let mut spans = Vec::new();
    match row {
        Row::Wip => {
            spans.push(Span::raw(" ".repeat(REF_WIDTH)));
            spans.push(Span::raw(GAP));
            spans.extend(rail_spans(rails, columns.rails, None));
            spans.push(Span::raw(GAP));
            spans.push(Span::styled(
                fit("WIP", columns.message),
                Style::new()
                    .fg(theme::TEXT_MUTED)
                    .add_modifier(Modifier::ITALIC),
            ));
            spans.push(Span::raw(" ".repeat(columns.trailing())));
        }
        Row::Commit(commit) => {
            let label = shown_ref(commit);
            spans.extend(ref_spans(commit, label));
            spans.extend(rail_spans(
                rails,
                columns.rails,
                label.map(|label| (commit.column, label.color_index)),
            ));
            spans.push(Span::raw(GAP));
            spans.extend(message_spans(commit, columns.message));
            if commit.is_stash {
                // The GUI leaves a stash's author and date blank (`CommitRow.svelte`).
                spans.push(Span::raw(" ".repeat(columns.trailing())));
            } else {
                spans.push(Span::raw(GAP));
                spans.extend(author_spans(&commit.author_name, columns.author));
                let muted = Style::new().fg(theme::TEXT_MUTED);
                if let Some(width) = columns.date {
                    spans.push(Span::raw(GAP));
                    spans.push(Span::styled(
                        format!(
                            "{:>width$}",
                            labels::relative(commit.author_timestamp, now_minute)
                        ),
                        muted,
                    ));
                }
                if let Some(width) = columns.sha {
                    spans.push(Span::raw(GAP));
                    spans.push(Span::styled(fit(&commit.short_oid, width), muted));
                }
            }
        }
    }

    Line::from(spans)
}

/// The ref the GUI's `sortRefs` puts first (`src/lib/ref-pill-data.ts` at 259699f): the
/// checked-out branch, then a local branch, a tag, a remote branch, keeping the row's
/// order among equals. A stash's own ref is not shown: its row already reads as a stash.
fn shown_ref(commit: &GraphCommit) -> Option<&RefLabel> {
    pill_refs(commit).min_by_key(|label| {
        let kind = match label.ref_type {
            RefType::LocalBranch => 0,
            RefType::Tag => 1,
            RefType::Stash => 2,
            RefType::RemoteBranch => 3,
        };
        (!label.is_head, kind)
    })
}

fn pill_refs(commit: &GraphCommit) -> impl Iterator<Item = &RefLabel> + Clone {
    commit
        .refs
        .iter()
        .filter(|label| !matches!(label.ref_type, RefType::Stash))
}

/// A pill naming the ref, then a rule in its colour running to the graph column, which
/// `rail_spans` carries on to the node, as the GUI joins a pill to its commit.
fn ref_spans(commit: &GraphCommit, label: Option<&RefLabel>) -> Vec<Span<'static>> {
    let Some(label) = label else {
        return vec![Span::raw(" ".repeat(REF_WIDTH + GAP.len()))];
    };

    let icon = match label.ref_type {
        RefType::Tag => "◇ ",
        RefType::RemoteBranch => "◦ ",
        RefType::LocalBranch | RefType::Stash => "",
    };
    let more = pill_refs(commit).count() - 1;
    let more = if more > 0 {
        format!("+{more}")
    } else {
        String::new()
    };
    let pill_width = REF_WIDTH.saturating_sub(2 + cells(&more) + 2);
    let pill = format!(
        " {} ",
        truncate(&format!("{icon}{}", label.short_name), pill_width)
    );
    let rule_width = (REF_WIDTH + GAP.len() - 1).saturating_sub(cells(&pill) + cells(&more));

    let lane = theme::lane(label.color_index);
    let mut pill_style = Style::new()
        .fg(lane)
        .bg(theme::lane_tint(label.color_index));
    if label.is_head {
        pill_style = pill_style.add_modifier(Modifier::BOLD);
    }

    vec![
        Span::raw(" "),
        Span::styled(pill, pill_style),
        Span::styled(more, Style::new().fg(theme::TEXT_SUBTLE)),
        Span::styled("─".repeat(rule_width), Style::new().fg(lane)),
    ]
}

/// The row's rail cells, padded to `width`. On a row with a ref, the empty cells left of
/// the node carry the ref's rule through to it, and the node reaches out to meet it.
fn rail_spans(
    (rails, glyphs): (&[Cell], Glyphs),
    width: usize,
    rule: Option<(usize, usize)>,
) -> Vec<Span<'static>> {
    let mut spans: Vec<Span<'static>> = rails
        .iter()
        .enumerate()
        .map(|(x, &cell)| match rule {
            Some((column, color)) if x < rails::lane_x(column) && cell.is_empty() => {
                Span::styled("─", Style::new().fg(theme::lane(color)))
            }
            _ => {
                let cell = match rule {
                    Some((column, _)) if x == rails::lane_x(column) => cell.joined_from_left(),
                    _ => cell,
                };
                Span::styled(
                    cell.glyph(glyphs).to_string(),
                    Style::new().fg(theme::lane(cell.color)),
                )
            }
        })
        .collect();
    spans.push(Span::raw(" ".repeat(width.saturating_sub(rails.len()))));

    spans
}

fn message_spans(commit: &GraphCommit, width: usize) -> Vec<Span<'static>> {
    if commit.is_stash {
        return vec![Span::styled(
            fit(&commit.summary, width),
            Style::new()
                .fg(theme::TEXT_MUTED)
                .add_modifier(Modifier::ITALIC),
        )];
    }

    let text = Style::new().fg(theme::TEXT);
    let Some((kind, header, rest)) = labels::conventional(&commit.summary) else {
        return vec![Span::styled(fit(&commit.summary, width), text)];
    };

    let shown = truncate(header, width);
    let (colon, rest) = if shown == header {
        let colon = truncate(":", width.saturating_sub(cells(&shown)));
        let rest = fit(
            &format!(" {rest}"),
            width.saturating_sub(cells(&shown) + cells(&colon)),
        );
        (colon, rest)
    } else {
        (
            String::new(),
            " ".repeat(width.saturating_sub(cells(&shown))),
        )
    };

    vec![
        Span::styled(shown, Style::new().fg(theme::prefix(kind))),
        Span::styled(colon, Style::new().fg(theme::TEXT_MUTED)),
        Span::styled(rest, text),
    ]
}

/// The author's initials badge, then as much of the name as `width` leaves room for.
fn author_spans(name: &str, width: usize) -> Vec<Span<'static>> {
    let badge = format!(" {:<2} ", labels::initials(name));
    let name_width = width.saturating_sub(cells(&badge));

    let mut spans = vec![Span::styled(
        badge,
        Style::new()
            .fg(theme::TEXT_STRONG)
            .bg(theme::CHIP)
            .add_modifier(Modifier::BOLD),
    )];
    if name_width > 0 {
        spans.push(Span::styled(
            fit(&format!(" {name}"), name_width),
            Style::new().fg(theme::TEXT_MUTED),
        ));
    }

    spans
}

/// The selected row's detail, as the GUI's `CommitDetail` lays it out: the short hash in
/// the bar, then the message, the author, the parents and the changed files, scrolled.
fn draw_detail(frame: &mut Frame<'_>, app: &mut App, regions: &Regions) {
    let width = usize::from(regions.detail_rows.width);
    let (title, Listing { lines, file_rows }) = match app.detail() {
        None => (String::new(), Listing::default()),
        Some(Ok(Detail::Commit(commit, changes))) => (
            short_hash(&commit.oid).to_owned(),
            commit_lines(commit, changes, width),
        ),
        Some(Ok(Detail::Uncommitted(uncommitted))) => {
            ("WIP".to_owned(), uncommitted_lines(uncommitted, width))
        }
        Some(Err(error)) => {
            let mut lines = text_lines(
                "Could not read the detail",
                width,
                Style::new().fg(theme::DANGER).add_modifier(Modifier::BOLD),
            );
            lines.push(Line::default());
            lines.extend(text_lines(error, width, Style::new().fg(theme::TEXT_MUTED)));
            (String::new(), Listing::of(lines))
        }
    };

    let title_colour = if app.focus == Focus::Detail {
        theme::ACCENT
    } else {
        theme::TEXT_STRONG
    };
    frame.render_widget(
        Paragraph::new(Line::styled(
            title,
            Style::new().fg(title_colour).add_modifier(Modifier::BOLD),
        )),
        regions.detail_header,
    );

    let selected = file_rows.get(app.detail_file).copied();
    let height = usize::from(regions.detail_rows.height);
    app.detail_offset = selected.map_or(0, |line| scrolled(app.detail_offset, line, height));
    let highlight = Style::new().bg(selection(app.focus, Focus::Detail));
    let shown: Vec<Line<'_>> = lines
        .into_iter()
        .enumerate()
        .skip(app.detail_offset)
        .take(height)
        .map(|(index, line)| {
            if Some(index) == selected {
                line.style(highlight)
            } else {
                line
            }
        })
        .collect();
    frame.render_widget(Paragraph::new(shown), regions.detail_rows);
}

const fn strong() -> Style {
    Style::new()
        .fg(theme::TEXT_STRONG)
        .add_modifier(Modifier::BOLD)
}

/// The first seven characters of a hash, as the GUI shortens one.
fn short_hash(oid: &str) -> &str {
    oid.get(..SHA_WIDTH).unwrap_or(oid)
}

fn text_lines(text: &str, width: usize, style: Style) -> Vec<Line<'static>> {
    wrap(text, width)
        .into_iter()
        .map(|line| Line::styled(line, style))
        .collect()
}

/// A pane's lines, and which of them shows each file it lists.
#[derive(Default)]
struct Listing {
    lines: Vec<Line<'static>>,
    file_rows: Vec<usize>,
}

impl Listing {
    const fn of(lines: Vec<Line<'static>>) -> Self {
        Self {
            lines,
            file_rows: Vec::new(),
        }
    }

    fn push(&mut self, line: Line<'static>) {
        self.lines.push(line);
    }

    fn push_file(&mut self, file: &ChangedFile, width: usize) {
        self.file_rows.push(self.lines.len());
        self.lines.push(file_line(file, width));
    }
}

/// The working tree's changes in the sections of the GUI's staging panel: the conflicts
/// when there are any, the unstaged files unless they are none beside conflicts, then the
/// staged files.
fn uncommitted_lines(uncommitted: &Uncommitted, width: usize) -> Listing {
    let mut listing = Listing::of(text_lines("Uncommitted changes", width, strong()));
    listing.push(Line::default());

    let conflicts = !uncommitted.conflicted.is_empty();
    for (group, files) in uncommitted.groups() {
        let (label, shown) = match group {
            Group::Conflicted => ("Conflicted files", conflicts),
            Group::Unstaged => ("Unstaged files", !(conflicts && files.is_empty())),
            Group::Staged => ("Staged files", true),
        };
        if !shown {
            continue;
        }
        listing.push(clipped(
            vec![
                Span::styled(
                    label,
                    Style::new().fg(theme::TEXT).add_modifier(Modifier::BOLD),
                ),
                Span::raw(GAP),
                Span::styled(files.len().to_string(), Style::new().fg(theme::TEXT_MUTED)),
            ],
            width,
        ));
        for file in files {
            listing.push_file(file, width);
        }
        listing.push(Line::default());
    }

    listing
}

fn commit_lines(commit: &Commit, changes: &Changes, width: usize) -> Listing {
    let mut lines = text_lines(&commit.summary, width, strong());
    lines.push(Line::default());
    if let Some(body) = commit.body.as_deref().filter(|body| !body.is_empty()) {
        lines.extend(text_lines(body, width, Style::new().fg(theme::TEXT)));
        lines.push(Line::default());
    }

    let badge = format!(" {:<2} ", labels::initials(&commit.author_name));
    let indent = " ".repeat(cells(&badge) + 1);
    let beside = width.saturating_sub(indent.len());
    let muted = Style::new().fg(theme::TEXT_MUTED);
    lines.push(Line::from(vec![
        Span::styled(
            badge,
            Style::new()
                .fg(theme::TEXT_STRONG)
                .bg(theme::CHIP)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
        Span::styled(truncate(&commit.author_name, beside), strong()),
    ]));
    for text in [
        commit.author_email.clone(),
        labels::date_time(commit.author_time, commit.author_offset_minutes),
    ] {
        lines.push(Line::from(vec![
            Span::raw(indent.clone()),
            Span::styled(truncate(&text, beside), muted),
        ]));
    }
    lines.push(Line::default());

    if !commit.parents.is_empty() {
        lines.extend(parent_lines(&commit.parents, width));
        lines.push(Line::default());
    }

    let mut listing = Listing::of(lines);
    listing.push(changes_header(changes, width));
    for file in &changes.files {
        listing.push_file(file, width);
    }

    listing
}

/// "Parent" or "Parents", then each parent's short hash, the first in the accent tone
/// as the GUI's first-parent chip is, running on to further lines when they fill one.
fn parent_lines(parents: &[String], width: usize) -> Vec<Line<'static>> {
    let label = if parents.len() > 1 {
        "Parents"
    } else {
        "Parent"
    };
    let mut lines = Vec::new();
    let mut spans = vec![Span::styled(label, Style::new().fg(theme::TEXT_SUBTLE))];
    let mut used = label.len();
    for (index, parent) in parents.iter().enumerate() {
        let hash = short_hash(parent);
        if used + GAP.len() + hash.len() > width && used > label.len() {
            lines.push(Line::from(std::mem::take(&mut spans)));
            spans.push(Span::raw(" ".repeat(label.len())));
            used = label.len();
        }
        let style = if index == 0 {
            Style::new()
                .fg(theme::ACCENT)
                .bg(theme::over_panel(theme::ACCENT, 14))
        } else {
            Style::new().fg(theme::TEXT).bg(theme::CHIP)
        };
        spans.push(Span::raw(GAP));
        spans.push(Span::styled(hash.to_owned(), style));
        used += GAP.len() + hash.len();
    }
    lines.push(Line::from(spans));
    lines
}

/// The count of files changed with the lines added and removed, as the GUI's
/// `ChangedFileList` heads its files.
fn changes_header(changes: &Changes, width: usize) -> Line<'static> {
    let count = changes.files.len();
    let noun = if count == 1 { "file" } else { "files" };
    let mut header = vec![Span::styled(
        format!("{count} {noun} changed"),
        Style::new().fg(theme::TEXT),
    )];
    let counts = [
        (changes.insertions, '+', theme::SUCCESS),
        (changes.deletions, '−', theme::DANGER),
    ];
    for (lines, sign, colour) in counts.into_iter().filter(|&(lines, ..)| lines > 0) {
        let gap = if header.len() == 1 { GAP } else { " " };
        header.push(Span::raw(gap));
        header.push(Span::styled(
            format!("{sign}{lines}"),
            Style::new().fg(colour),
        ));
    }

    clipped(header, width)
}

/// A changed file in the GUI's default "filename first" style: its status letter, its
/// name, then its folder muted. A rename names the old file before the new one, and a
/// move names both folders.
fn file_line(file: &ChangedFile, width: usize) -> Line<'static> {
    let (letter, colour) = match file.status {
        Status::Added => ('A', theme::SUCCESS),
        Status::Modified => ('M', theme::WARNING),
        Status::Deleted => ('D', theme::DANGER),
        Status::Renamed => ('R', theme::INFO),
        Status::Typechange => ('T', theme::lane(3)),
        Status::Conflicted => ('C', theme::WARNING),
    };
    let path = file.path.to_string();
    let old_path = file.old_path.as_ref().map(ToString::to_string);
    let (directory, name) = split_path(&path);
    let previous = old_path.as_deref().map(split_path);
    let moved = previous.is_some_and(|(old_directory, _)| old_directory != directory);

    let mut spans = vec![
        Span::styled(
            format!(" {letter} "),
            Style::new()
                .fg(colour)
                .bg(theme::over_panel(colour, 6))
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
    ];
    if let Some((_, old_name)) = previous.filter(|&(_, old_name)| old_name != name) {
        spans.push(Span::styled(
            old_name.to_owned(),
            Style::new().fg(theme::TEXT),
        ));
        spans.push(Span::styled(" → ", Style::new().fg(theme::TEXT_SUBTLE)));
    }
    spans.push(Span::styled(
        name.to_owned(),
        Style::new().fg(theme::TEXT).add_modifier(Modifier::BOLD),
    ));

    let muted = Style::new().fg(theme::TEXT_MUTED);
    if let Some((old_directory, _)) = previous.filter(|_| moved) {
        let folder = |directory: &str| {
            if directory.is_empty() {
                "./".to_owned()
            } else {
                format!("{directory}/")
            }
        };
        spans.push(Span::styled(format!(" {}", folder(old_directory)), muted));
        spans.push(Span::styled(" → ", Style::new().fg(theme::TEXT_SUBTLE)));
        spans.push(Span::styled(folder(directory), muted));
    } else if !directory.is_empty() {
        spans.push(Span::styled(format!(" {directory}"), muted));
    }

    clipped(spans, width)
}

/// A path's folder and file name, the folder empty at the root.
fn split_path(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}

/// `spans` cut to `width` cells, the last one shown ending in `…` when cut.
fn clipped(spans: Vec<Span<'static>>, width: usize) -> Line<'static> {
    let mut used = 0;
    let mut kept = Vec::new();
    for span in spans {
        let span_width = cells(&span.content);
        if used + span_width <= width {
            used += span_width;
            kept.push(span);
            continue;
        }
        let room = width - used;
        if room > 0 {
            kept.push(Span::styled(truncate(&span.content, room), span.style));
        }
        break;
    }

    Line::from(kept)
}

/// `text` broken into lines of at most `width` cells at its spaces, a word wider than
/// that broken wherever it must be. Each line of `text` starts a line.
fn wrap(text: &str, width: usize) -> Vec<String> {
    if width == 0 {
        return Vec::new();
    }

    let mut lines = Vec::new();
    for paragraph in text.replace('\t', "    ").lines() {
        let mut line = String::new();
        let mut used = 0;
        for (index, word) in paragraph.split(' ').enumerate() {
            let word_width = cells(word);
            if index > 0 && used + 1 + word_width <= width {
                line.push(' ');
                line.push_str(word);
                used += 1 + word_width;
                continue;
            }
            if index > 0 {
                lines.push(std::mem::take(&mut line));
                used = 0;
            }
            for (grapheme, grapheme_width) in graphemes(word) {
                if used + grapheme_width > width {
                    lines.push(std::mem::take(&mut line));
                    used = 0;
                }
                line.push_str(grapheme);
                used += grapheme_width;
            }
        }
        lines.push(line);
    }

    lines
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

/// `text` cut to `width` display cells, ending in `…` when cut.
fn truncate(text: &str, width: usize) -> String {
    if cells(text) <= width {
        return text.to_owned();
    }

    let mut cut = String::new();
    let mut used = 0;
    for (grapheme, grapheme_width) in graphemes(text) {
        if used + grapheme_width + 1 > width {
            break;
        }
        cut.push_str(grapheme);
        used += grapheme_width;
    }
    if width > 0 {
        cut.push('…');
    }

    cut
}

/// `text` cut or padded to exactly `width` display cells.
fn fit(text: &str, width: usize) -> String {
    let cut = truncate(text, width);
    let padding = width.saturating_sub(cells(&cut));

    format!("{cut}{}", " ".repeat(padding))
}

/// The graphemes ratatui draws from `text`, each with the cells it takes. Ratatui drops a
/// grapheme holding a control character and places the rest whole, so measuring by
/// `char` would disagree with it wherever a cluster's width is not its chars' sum.
fn graphemes(text: &str) -> impl Iterator<Item = (&str, usize)> {
    text.graphemes(true)
        .filter(|grapheme| !grapheme.contains(char::is_control))
        .map(|grapheme| (grapheme, usize::from(grapheme.cell_width())))
}

/// The end of `text` that fits in `width` cells.
fn tail(text: &str, width: usize) -> &str {
    let mut used = 0;
    let mut start = text.len();
    for (index, grapheme) in text.grapheme_indices(true).rev() {
        used += usize::from(grapheme.cell_width());
        if used > width {
            break;
        }
        start = index;
    }

    &text[start..]
}

/// The cells `text` takes once ratatui draws it.
fn cells(text: &str) -> usize {
    graphemes(text).map(|(_, width)| width).sum()
}

#[cfg(test)]
mod tests {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use trunk_git::refs::{Head, LocalBranch, Refs};
    use trunk_git::types::{GraphCommit, RefLabel, RefType};

    use ratatui::layout::{Position, Rect};
    use ratatui::style::Style;

    use super::{draw, hints, keys, page};
    use crate::app::{Action, App, Motion, Notice};
    use crate::detail::{
        ChangedFile, Changes, Changeset, Commit, Detail, RepoPath, Selection, Status, Uncommitted,
    };
    use crate::diff::{DiffLine, FileDiff, Hunk, Origin};
    use crate::{keymap, theme};

    const NOW_MINUTE: i64 = 30_000_000;

    /// Each screen row as the symbols of its cells, left to right.
    fn cells(app: &mut App, width: u16, height: u16) -> Vec<Vec<String>> {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| draw(frame, app, NOW_MINUTE)).unwrap();

        let buffer = terminal.backend().buffer();
        (0..height)
            .map(|y| {
                (0..width)
                    .map(|x| buffer[(x, y)].symbol().to_owned())
                    .collect()
            })
            .collect()
    }

    fn screen(app: &mut App, width: u16, height: u16) -> Vec<String> {
        cells(app, width, height)
            .into_iter()
            .map(|row| row.concat())
            .collect()
    }

    fn commit() -> GraphCommit {
        let main = RefLabel {
            name: "refs/heads/main".to_owned(),
            short_name: "main".to_owned(),
            ref_type: RefType::LocalBranch,
            is_head: true,
            color_index: 0,
        };
        GraphCommit {
            oid: "c".to_owned(),
            short_oid: "abc1234".to_owned(),
            summary: "feat: add search".to_owned(),
            body: None,
            author_name: "Ada Lovelace".to_owned(),
            author_email: String::new(),
            author_timestamp: (NOW_MINUTE - 60 * 24 * 95) * 60,
            parent_oids: Vec::new(),
            column: 0,
            color_index: 0,
            edges: Vec::new(),
            refs: vec![main],
            is_head: true,
            is_merge: false,
            is_branch_tip: true,
            is_stash: false,
            in_head_chain: true,
            lane_ref: None,
        }
    }

    fn app() -> App {
        app_of(commit())
    }

    fn app_of(commit: GraphCommit) -> App {
        let refs = Refs {
            head: Head::Branch("main".to_owned()),
            local: vec![LocalBranch {
                name: "main".to_owned(),
                is_head: true,
                upstream: None,
                tip: Some("c".to_owned()),
                ahead: 0,
                behind: 0,
                last_commit_timestamp: 0,
            }],
            ..Refs::default()
        };

        let mut app = App::new("trunk".to_owned(), &refs, vec![commit], false);
        // The graph's tests measure its columns across the width the detail pane leaves.
        app.apply(Action::ToggleDetail, 1);
        app
    }

    fn line_with<'a>(screen: &'a [String], text: &str) -> &'a str {
        screen
            .iter()
            .find(|line| line.contains(text))
            .unwrap_or_else(|| panic!("no line holds {text:?} in\n{}", screen.join("\n")))
    }

    #[test]
    fn the_sidebar_lists_branches_under_a_counted_heading_with_head_marked() {
        let mut app = app();

        let screen = screen(&mut app, 120, 10);

        assert!(line_with(&screen, "LOCAL (1)").contains('▾'));
        assert!(line_with(&screen, "• main").contains("HEAD"));
        assert!(screen[0].contains("main"), "{:?}", screen[0]);
    }

    #[test]
    fn a_page_is_the_rows_the_focused_pane_shows() {
        let area = Rect::new(0, 0, 80, 10);
        let mut app = app();
        app.apply(Action::ToggleDetail, 7);
        let graph = page(area, &app);
        app.apply(Action::PreviousPane, 7);
        let sidebar = page(area, &app);
        app.apply(Action::ToggleDetail, 7);
        app.apply(Action::PreviousPane, 7);

        assert_eq!((graph, sidebar, page(area, &app)), (7, 8, 7));
    }

    #[test]
    fn a_hidden_sidebar_gives_the_graph_the_whole_width() {
        let mut app = app();
        app.apply(Action::ToggleSidebar, 7);

        let screen = screen(&mut app, 120, 10);

        assert!(screen[1].starts_with(" BRANCH/TAG"), "{:?}", screen[1]);
        assert!(!screen.iter().any(|line| line.contains("LOCAL")));
    }

    #[test]
    fn a_single_commit_is_counted_in_the_singular() {
        let mut app = app();

        let screen = screen(&mut app, 120, 10);

        assert!(
            screen[9].trim_end().ends_with(" 1 commit"),
            "{:?}",
            screen[9]
        );
    }

    #[test]
    fn a_narrow_footer_drops_the_hints_that_would_run_into_the_count() {
        let footer = |width| screen(&mut app(), width, 10)[9].trim_end().to_owned();

        assert_eq!(
            (footer(52), footer(51)),
            (
                " ? keys   j/k move   enter files   / find  1 commit".to_owned(),
                " ? keys   j/k move   enter files          1 commit".to_owned()
            )
        );
    }

    fn footer(app: &mut App) -> String {
        screen(app, 132, 12)[11].clone()
    }

    #[test]
    fn the_footer_on_the_graph_offers_the_files_finding_and_quitting() {
        let hints = footer(&mut app());

        assert!(
            hints.starts_with(
                " ? keys   j/k move   enter files   / find   h/l pane   [/] hide   q quit "
            ),
            "{hints:?}"
        );
    }

    #[test]
    fn the_footer_on_the_graph_offers_the_next_match_once_a_search_ran() {
        let mut app = app();
        typed(&mut app, "/add<enter>");

        let hints = footer(&mut app);

        assert!(
            hints.starts_with(" ? keys   j/k move   enter files   / find   n/N next   h/l pane "),
            "{hints:?}"
        );
    }

    /// Presses `keys` on `app`, as [`crate::keyboard::parse`] reads them.
    fn typed(app: &mut App, keys: &str) {
        for key in crate::keyboard::parse(keys) {
            keymap::press(app, key, Rect::new(0, 0, 132, 12));
        }
    }

    #[test]
    fn the_footer_shows_the_query_typed_after_a_slash() {
        let mut app = app();
        typed(&mut app, "/fix");

        let footer = footer(&mut app);

        assert!(footer.starts_with(" /fix   "), "{footer:?}");
    }

    #[test]
    fn a_search_that_finds_nothing_says_so_in_the_footer() {
        let mut app = app();
        typed(&mut app, "/zzz<enter>");

        let footer = footer(&mut app);

        assert!(
            footer.starts_with(" no commit matches \"zzz\"  "),
            "{footer:?}"
        );
    }

    #[test]
    fn the_cursor_sits_after_the_query_typed() {
        let mut app = app();
        typed(&mut app, "/fix");
        let mut terminal = Terminal::new(TestBackend::new(132, 12)).unwrap();

        terminal
            .draw(|frame| draw(frame, &mut app, NOW_MINUTE))
            .unwrap();

        assert_eq!(
            terminal.get_cursor_position().unwrap(),
            Position::new(5, 11)
        );
    }

    #[test]
    fn a_query_too_long_for_the_footer_shows_its_end() {
        let mut app = app();
        typed(&mut app, &format!("/{}end", "x".repeat(200)));

        let footer = footer(&mut app);

        assert_eq!(footer, format!(" /{}end  1 commit ", "x".repeat(116)));
    }

    #[test]
    fn a_notice_takes_the_place_of_the_keys_in_the_footer() {
        let mut app = app();
        app.note(Notice::NotFollowing("too many open files".to_owned()));

        let footer = footer(&mut app);

        assert!(
            footer.starts_with(" not following changes: too many open files  "),
            "{footer:?}"
        );
    }

    #[test]
    fn the_footer_in_the_sidebar_offers_showing_the_refs_commit() {
        let mut app = app();
        app.apply(Action::FocusLeft, 1);

        let hints = footer(&mut app);

        assert!(
            hints.starts_with(" ? keys   j/k move   enter show   esc back   h/l pane "),
            "{hints:?}"
        );
    }

    #[test]
    fn the_footer_in_the_files_offers_the_diff_and_the_editor() {
        let mut app = detail_app(Ok(Detail::Commit(detail_commit(), detail_changes())));
        app.apply(Action::FocusRight, 1);

        let hints = footer(&mut app);

        assert!(
            hints.starts_with(" ? keys   j/k file   enter diff   e edit   esc back   h/l pane "),
            "{hints:?}"
        );
    }

    macro_rules! wip_files_footer_cases {
        ($($name:ident: $conflicted:expr, [$($move:expr),*] => $expected:expr,)*) => {$(
            #[test]
            fn $name() {
                let changes = uncommitted($conflicted);
                let mut app = wip_app(changes);
                app.apply(Action::FocusRight, 1);
                $(app.apply($move, 1);)*

                let hints = footer(&mut app);

                assert!(hints.starts_with($expected), "{hints:?}");
            }
        )*};
    }

    wip_files_footer_cases! {
        the_footer_on_an_unstaged_file_offers_to_stage_it: Vec::new(), []
            => " ? keys   j/k file   enter diff   s stage   e edit   esc back   h/l pane ",
        the_footer_on_a_staged_file_offers_to_unstage_it:
            Vec::new(), [Action::Move(Motion::Down), Action::Move(Motion::Down)]
            => " ? keys   j/k file   enter diff   u unstage   e edit   esc back   h/l pane ",
        the_footer_on_a_conflicted_file_offers_no_staging:
            vec![changed("c.rs", None, Status::Conflicted)], []
            => " ? keys   j/k file   enter diff   e edit   esc back   h/l pane ",
    }

    #[test]
    fn the_footer_in_the_diff_offers_the_files_the_hunks_and_the_editor() {
        let hints = footer(&mut diff_app(Ok(sample_diff())));

        assert!(
            hints.starts_with(" ? keys   j/k move   J/K file   }/{ hunk   e edit   esc back "),
            "{hints:?}"
        );
    }

    /// An app on uncommitted changes with `a.rs` open in the diff from `changeset`, after
    /// `moves` among the files.
    fn wip_diff_app(moves: &[Action], changeset: Changeset) -> App {
        let mut app = wip_app(uncommitted(Vec::new()));
        app.apply(Action::FocusRight, 1);
        for &action in moves {
            app.apply(action, 1);
        }
        app.apply(Action::Open, 1);
        app.show_diff(changeset, "a.rs".into(), Ok(sample_diff()));

        app
    }

    macro_rules! wip_diff_footer_cases {
        ($($name:ident: [$($move:expr),*], $changeset:expr => $expected:expr,)*) => {$(
            #[test]
            fn $name() {
                let mut app = wip_diff_app(&[$($move),*], $changeset);

                let hints = footer(&mut app);

                assert!(hints.starts_with($expected), "{hints:?}");
            }
        )*};
    }

    wip_diff_footer_cases! {
        the_footer_in_an_unstaged_diff_offers_to_stage_the_hunk_under_the_cursor: [], Changeset::Unstaged
            => " ? keys   j/k move   J/K file   }/{ hunk   s stage hunk   e edit   esc back ",
        the_footer_in_a_staged_diff_offers_to_unstage_the_hunk_under_the_cursor:
            [Action::Move(Motion::Down), Action::Move(Motion::Down)], Changeset::Staged
            => " ? keys   j/k move   J/K file   }/{ hunk   u unstage hunk   e edit   esc back ",
    }

    macro_rules! hint_key_cases {
        ($($name:ident: $app:expr,)*) => {$(
            #[test]
            fn $name() {
                let app = $app;

                let idle: Vec<String> = hints(&app)
                    .into_iter()
                    .flat_map(|(named, _)| named)
                    .filter(|&&key| keymap::action(key).is_none())
                    .map(|key| keys::spelt(std::slice::from_ref(key)))
                    .collect();

                assert_eq!(idle, Vec::<String>::new());
            }
        )*};
    }

    hint_key_cases! {
        every_key_the_graph_hints_does_something: app(),
        every_key_the_graph_hints_after_a_search_does_something: {
            let mut app = app();
            typed(&mut app, "/add<enter>");
            app
        },
        every_key_the_sidebar_hints_does_something: {
            let mut app = app();
            app.apply(Action::FocusLeft, 1);
            app
        },
        every_key_an_unstaged_file_hints_does_something: {
            let mut app = wip_app(uncommitted(Vec::new()));
            app.apply(Action::FocusRight, 1);
            app
        },
        every_key_a_staged_file_hints_does_something: {
            let mut app = wip_app(uncommitted(Vec::new()));
            app.apply(Action::FocusRight, 1);
            app.apply(Action::Move(Motion::Down), 1);
            app.apply(Action::Move(Motion::Down), 1);
            app
        },
        every_key_an_unstaged_diff_hints_does_something: wip_diff_app(&[], Changeset::Unstaged),
        every_key_a_staged_diff_hints_does_something: wip_diff_app(
            &[Action::Move(Motion::Down), Action::Move(Motion::Down)],
            Changeset::Staged,
        ),
    }

    #[test]
    fn the_graph_scrolls_to_keep_the_selection_on_screen() {
        let commits = (0..20)
            .map(|n| GraphCommit {
                oid: format!("c{n}"),
                summary: format!("commit number {n}"),
                refs: Vec::new(),
                ..commit()
            })
            .collect();
        let mut app = App::new("trunk".to_owned(), &Refs::default(), commits, false);
        app.apply(Action::ToggleDetail, 7);
        app.apply(Action::Move(Motion::Bottom), 7);

        let screen = screen(&mut app, 120, 10).join("\n");

        assert!(screen.contains("commit number 19"), "{screen}");
        assert!(!screen.contains("commit number 0 "), "{screen}");
    }

    #[test]
    fn a_stash_row_carries_no_ref_pill() {
        let mut commit = commit();
        let stash_label = RefLabel {
            name: "refs/stash".to_owned(),
            short_name: "stash".to_owned(),
            ref_type: RefType::Stash,
            is_head: false,
            color_index: 1,
        };
        commit.is_stash = true;
        commit.refs = vec![stash_label];
        commit.summary = "On main: experiment".to_owned();
        let mut app = app_of(commit);

        let screen = screen(&mut app, 120, 10);

        assert!(!line_with(&screen, "On main: experiment").contains("stash"));
    }

    #[test]
    fn a_stash_row_shows_neither_author_nor_date() {
        let mut commit = commit();
        commit.is_stash = true;
        commit.refs = Vec::new();
        commit.summary = "On main: experiment".to_owned();
        let mut app = app_of(commit);

        let screen = screen(&mut app, 120, 10);

        let row = line_with(&screen, "On main: experiment");
        for part in ["Ada", "AL", "ago"] {
            assert!(!row.contains(part), "{part:?} shown in {row:?}");
        }
    }

    #[test]
    fn a_branch_shows_how_far_it_is_ahead_of_and_behind_its_upstream() {
        let refs = Refs {
            local: vec![LocalBranch {
                name: "feature".to_owned(),
                is_head: false,
                upstream: None,
                tip: None,
                ahead: 2,
                behind: 1,
                last_commit_timestamp: 0,
            }],
            ..Refs::default()
        };
        let mut app = App::new("trunk".to_owned(), &refs, Vec::new(), false);
        app.apply(Action::ToggleDetail, 7);

        let screen = screen(&mut app, 120, 10);

        assert!(
            line_with(&screen, "feature")
                .trim_end()
                .ends_with("↑2 ↓1 │")
        );
    }

    #[test]
    fn a_long_branch_name_stops_short_of_the_divider() {
        let refs = Refs {
            local: vec![LocalBranch {
                name: "feature/notifications-email-digest".to_owned(),
                is_head: false,
                upstream: None,
                tip: Some("c".to_owned()),
                ahead: 0,
                behind: 0,
                last_commit_timestamp: 0,
            }],
            ..Refs::default()
        };
        let mut app = App::new("trunk".to_owned(), &refs, Vec::new(), false);

        let screen = screen(&mut app, 120, 10);

        assert!(line_with(&screen, "feature/").contains("… │"));
    }

    #[test]
    fn a_commit_row_shows_its_ref_node_message_author_and_age() {
        let mut app = app();

        let screen = screen(&mut app, 132, 10);

        let row = line_with(&screen, "feat: add search");
        for part in ["main", "●", "AL", "Ada Lovelace", "3mo ago"] {
            assert!(row.contains(part), "{part:?} missing from {row:?}");
        }
    }

    fn label(short_name: &str, ref_type: RefType) -> RefLabel {
        RefLabel {
            name: String::new(),
            short_name: short_name.to_owned(),
            ref_type,
            is_head: false,
            color_index: 0,
        }
    }

    #[test]
    fn a_row_names_the_checked_out_branch_before_another_branch() {
        let mut commit = commit();
        let mut main = label("main", RefType::LocalBranch);
        main.is_head = true;
        commit.refs = vec![label("feature", RefType::LocalBranch), main];
        let mut app = app_of(commit);

        let screen = screen(&mut app, 120, 10);

        assert!(!line_with(&screen, "feat: add search").contains("feature"));
    }

    #[test]
    fn a_row_names_a_tag_before_a_remote_branch_as_the_gui_does() {
        let mut commit = commit();
        commit.refs = vec![
            label("origin/main", RefType::RemoteBranch),
            label("v1", RefType::Tag),
        ];
        let mut app = app_of(commit);

        let screen = screen(&mut app, 120, 10);

        assert!(line_with(&screen, "feat: add search").contains("◇ v1"));
    }

    /// The style of the cell where `text` starts on the screen.
    fn style_of(app: &mut App, text: &str) -> Style {
        let mut terminal = Terminal::new(TestBackend::new(132, 30)).unwrap();
        terminal.draw(|frame| draw(frame, app, NOW_MINUTE)).unwrap();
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

    #[test]
    fn the_colon_after_a_conventional_type_is_muted_as_in_the_gui() {
        let mut app = app();

        assert_eq!(style_of(&mut app, ": add").fg, Some(theme::TEXT_MUTED));
    }

    #[test]
    fn the_author_and_date_are_muted_as_in_the_gui() {
        let mut app = app();

        let colours = (
            style_of(&mut app, "Ada Lovelace").fg,
            style_of(&mut app, "3mo ago").fg,
        );

        assert_eq!(colours, (Some(theme::TEXT_MUTED), Some(theme::TEXT_MUTED)));
    }

    #[test]
    fn the_initials_badge_is_strong_text_on_a_chip_as_the_gui_avatar_is() {
        let mut app = app();

        let style = style_of(&mut app, " AL ");

        assert_eq!(
            (style.fg, style.bg),
            (Some(theme::TEXT_STRONG), Some(theme::CHIP))
        );
    }

    #[test]
    fn a_commit_row_ends_with_its_short_sha_as_in_the_gui() {
        let mut app = app();

        let screen = screen(&mut app, 120, 10);

        assert!(screen[1].contains("SHA"), "{:?}", screen[1]);
        let row = line_with(&screen, "feat: add search").trim_end();
        assert!(row.ends_with("3mo ago  abc1234"), "{row:?}");
    }

    #[test]
    fn a_ref_name_of_emoji_presentation_sequences_is_cut_to_its_column() {
        let mut commit = commit();
        commit.refs[0].short_name = "\u{2764}\u{fe0f}".repeat(20);
        let mut app = app_of(commit);

        let screen = screen(&mut app, 120, 10);

        assert!(line_with(&screen, "feat: add search").contains('…'));
    }

    /// The cell the date starts in on the row whose message is `summary`.
    fn date_cell(summary: &str, width: u16) -> Option<usize> {
        let mut commit = commit();
        commit.summary = summary.to_owned();
        let mut app = app_of(commit);

        let rows = cells(&mut app, width, 10);

        let row = rows.iter().find(|row| row.concat().contains("3mo ago"));
        row.and_then(|row| row.iter().position(|symbol| symbol == "3"))
    }

    macro_rules! alignment_cases {
        ($($name:ident: $summary:expr, $width:expr,)*) => {$(
            #[test]
            fn $name() {
                let plain = date_cell("fix: plain words", $width);

                assert!(plain.is_some(), "no date on the plain row");
                assert_eq!(date_cell($summary, $width), plain);
            }
        )*};
    }

    alignment_cases! {
        a_character_that_joins_the_next_into_one_cluster_keeps_the_row_aligned:
            "fix: \u{600}<b> \u{600}&x", 120,
        a_control_character_in_a_message_keeps_the_row_aligned: "fix: a\tthing", 120,
        a_cut_header_ending_before_a_wide_character_keeps_the_row_aligned:
            &format!("feat({}): x", "\u{65e5}".repeat(16)), 100,
    }

    #[test]
    fn the_author_name_takes_the_room_the_message_leaves() {
        let mut app = app();

        let screen = screen(&mut app, 120, 10);

        let row = line_with(&screen, "feat: add search");
        assert!(row.contains(" AL  Ada Love… "), "{row:?}");
    }

    #[test]
    fn a_narrow_terminal_drops_the_sha_before_the_author_name() {
        let mut app = app();

        let screen = screen(&mut app, 100, 10);

        let row = line_with(&screen, "feat: add search");
        assert!(row.contains("Ada L…") && row.contains("3mo ago"), "{row:?}");
        assert!(!row.contains("abc1234"), "{row:?}");
    }

    #[test]
    fn a_narrower_terminal_drops_the_date_and_the_name_before_the_message() {
        let mut app = app();

        let screen = screen(&mut app, 80, 10);

        let row = line_with(&screen, "feat: add search");
        assert!(row.contains("AL") && !row.contains("Ada"), "{row:?}");
        assert!(!row.contains("ago"), "{row:?}");
    }

    fn detail_commit() -> Commit {
        Commit {
            oid: "1234567890abcdef".to_owned(),
            summary: "feat: add search".to_owned(),
            body: Some("Why it matters.".to_owned()),
            author_name: "Ada Lovelace".to_owned(),
            author_email: "ada@example.invalid".to_owned(),
            author_time: 1_796_343_240,
            author_offset_minutes: 0,
            parents: vec!["1111111aaaa".to_owned(), "2222222bbbb".to_owned()],
        }
    }

    fn changed(path: &str, old_path: Option<&str>, status: Status) -> ChangedFile {
        ChangedFile {
            path: path.into(),
            old_path: old_path.map(RepoPath::from),
            status,
        }
    }

    fn detail_changes() -> Changes {
        Changes {
            files: vec![
                changed("src/app.rs", None, Status::Modified),
                changed("src/new.rs", Some("src/old.rs"), Status::Renamed),
                changed("README.md", None, Status::Added),
            ],
            insertions: 12,
            deletions: 4,
        }
    }

    /// The app with its detail pane shown, holding `read` for the selected commit `c`.
    fn detail_app(read: Result<Detail, String>) -> App {
        let mut app = app();
        app.apply(Action::ToggleDetail, 1);
        app.show_detail(Selection::Commit("c".to_owned()), read);
        app
    }

    /// The app on a worktree with uncommitted changes, its detail pane showing `changes`
    /// for the selected WIP row.
    fn wip_app(changes: Uncommitted) -> App {
        let mut app = App::new("trunk".to_owned(), &Refs::default(), vec![commit()], true);
        app.show_detail(Selection::Wip, Ok(Detail::Uncommitted(changes)));
        app
    }

    /// The detail pane's columns of the screen, which on a 132-cell screen are its last 40.
    fn detail_pane(app: &mut App, height: u16) -> Vec<String> {
        cells(app, 132, height)
            .into_iter()
            .map(|row| row[92..].concat())
            .collect()
    }

    #[test]
    fn a_commit_with_no_changed_files_shows_its_detail_from_the_top() {
        let mut commit = detail_commit();
        commit.body = Some("A line of the body.\n".repeat(30));
        let mut app = detail_app(Ok(Detail::Commit(
            commit,
            Changes {
                files: Vec::new(),
                insertions: 0,
                deletions: 0,
            },
        )));

        let pane = detail_pane(&mut app, 12);

        assert!(line_with(&pane, "feat: add search").contains("feat"));
    }

    #[test]
    fn the_detail_pane_shows_the_commit_message_author_date_and_parents() {
        let mut app = detail_app(Ok(Detail::Commit(detail_commit(), detail_changes())));

        let pane = detail_pane(&mut app, 30);

        let shown: Vec<&str> = pane.iter().map(|line| line.trim_end()).collect();
        assert_eq!(
            shown[1..13],
            [
                "│ 1234567",
                "│ feat: add search",
                "│",
                "│ Why it matters.",
                "│",
                "│  AL  Ada Lovelace",
                "│      ada@example.invalid",
                "│      Dec 4, 2026, 12:14 AM",
                "│",
                "│ Parents  1111111  2222222",
                "│",
                "│ 3 files changed  +12 −4",
            ]
        );
    }

    #[test]
    fn each_changed_file_shows_its_status_then_its_name_then_its_folder() {
        let mut app = detail_app(Ok(Detail::Commit(detail_commit(), detail_changes())));

        let pane = detail_pane(&mut app, 30);

        let shown: Vec<&str> = pane.iter().map(|line| line.trim_end()).collect();
        assert_eq!(
            shown[13..16],
            [
                "│  M  app.rs src",
                "│  R  old.rs → new.rs src",
                "│  A  README.md",
            ]
        );
    }

    #[test]
    fn a_file_moved_between_folders_names_both() {
        let changes = Changes {
            files: vec![changed("src/a.rs", Some("lib/a.rs"), Status::Renamed)],
            ..Changes::default()
        };
        let mut app = detail_app(Ok(Detail::Commit(detail_commit(), changes)));

        let pane = detail_pane(&mut app, 30);

        assert!(
            pane.iter()
                .any(|line| line.trim_end() == "│  R  a.rs lib/ → src/"),
            "{pane:#?}"
        );
    }

    #[test]
    fn a_long_message_wraps_at_word_breaks_within_the_pane() {
        let commit = Commit {
            body: Some("one two three four five six seven eight nine ten eleven".to_owned()),
            ..detail_commit()
        };
        let mut app = detail_app(Ok(Detail::Commit(commit, Changes::default())));

        let pane = detail_pane(&mut app, 30);

        let shown: Vec<&str> = pane.iter().map(|line| line.trim_end()).collect();
        assert_eq!(
            shown[4..6],
            [
                "│ one two three four five six seven",
                "│ eight nine ten eleven",
            ]
        );
    }

    #[test]
    fn a_word_wider_than_the_pane_is_broken_across_lines() {
        let commit = Commit {
            summary: "x".repeat(50),
            ..detail_commit()
        };
        let mut app = detail_app(Ok(Detail::Commit(commit, Changes::default())));

        let pane = detail_pane(&mut app, 30);

        assert_eq!(pane[2].trim_end(), format!("│ {}", "x".repeat(37)));
        assert_eq!(pane[3].trim_end(), format!("│ {}", "x".repeat(13)));
    }

    #[test]
    fn a_single_parent_and_a_single_file_are_named_in_the_singular() {
        let commit = Commit {
            parents: vec!["1111111aaaa".to_owned()],
            ..detail_commit()
        };
        let changes = Changes {
            files: vec![changed("a", None, Status::Modified)],
            insertions: 1,
            deletions: 0,
        };
        let mut app = detail_app(Ok(Detail::Commit(commit, changes)));

        let pane = detail_pane(&mut app, 30);

        let shown: Vec<&str> = pane.iter().map(|line| line.trim_end()).collect();
        assert!(shown.contains(&"│ Parent  1111111"), "{pane:#?}");
        assert!(shown.contains(&"│ 1 file changed  +1"), "{pane:#?}");
    }

    #[test]
    fn the_first_parent_takes_the_accent_tone_and_the_rest_the_neutral_one() {
        let mut app = detail_app(Ok(Detail::Commit(detail_commit(), detail_changes())));

        let (first, second) = (style_of(&mut app, "1111111"), style_of(&mut app, "2222222"));

        assert_eq!(first.fg, Some(theme::ACCENT));
        assert_eq!(second.fg, Some(theme::TEXT));
    }

    #[test]
    fn line_counts_are_in_the_diff_colours() {
        let mut app = detail_app(Ok(Detail::Commit(detail_commit(), detail_changes())));

        let colours = (style_of(&mut app, "+12").fg, style_of(&mut app, "−4").fg);

        assert_eq!(colours, (Some(theme::SUCCESS), Some(theme::DANGER)));
    }

    macro_rules! badge_cases {
        ($($name:ident: $status:expr => $letter:literal, $colour:expr,)*) => {$(
            #[test]
            fn $name() {
                let changes = Changes {
                    files: vec![changed("zzz", None, $status)],
                    ..Changes::default()
                };
                let mut app = detail_app(Ok(Detail::Commit(detail_commit(), changes)));

                let style = style_of(&mut app, concat!(" ", $letter, "  zzz"));

                assert_eq!(style.fg, Some($colour));
            }
        )*};
    }

    badge_cases! {
        an_added_file_is_marked_a_as_the_gui_marks_it: Status::Added => "A", theme::SUCCESS,
        a_modified_file_is_marked_m_as_the_gui_marks_it: Status::Modified => "M", theme::WARNING,
        a_deleted_file_is_marked_d_as_the_gui_marks_it: Status::Deleted => "D", theme::DANGER,
        a_renamed_file_is_marked_r_as_the_gui_marks_it: Status::Renamed => "R", theme::INFO,
        a_typechange_is_marked_t_as_the_gui_marks_it: Status::Typechange => "T", theme::lane(3),
        a_conflicted_file_is_marked_c_as_the_gui_marks_it:
            Status::Conflicted => "C", theme::WARNING,
    }

    /// `a.rs` changed on both sides and `new.rs` untracked, with `conflicted` conflicts.
    fn uncommitted(conflicted: Vec<ChangedFile>) -> Uncommitted {
        Uncommitted {
            conflicted,
            unstaged: vec![
                changed("a.rs", None, Status::Modified),
                changed("new.rs", None, Status::Added),
            ],
            staged: vec![changed("a.rs", None, Status::Modified)],
        }
    }

    #[test]
    fn the_wip_row_lists_its_unstaged_files_then_its_staged_files() {
        let mut app = wip_app(uncommitted(Vec::new()));

        let pane = detail_pane(&mut app, 30);

        let shown: Vec<&str> = pane.iter().map(|line| line.trim_end()).collect();
        assert_eq!(
            shown[1..11],
            [
                "│ WIP",
                "│ Uncommitted changes",
                "│",
                "│ Unstaged files  2",
                "│  M  a.rs",
                "│  A  new.rs",
                "│",
                "│ Staged files  1",
                "│  M  a.rs",
                "│",
            ]
        );
    }

    #[test]
    fn the_wip_row_with_nothing_staged_still_lists_the_staged_files() {
        let mut nothing_staged = uncommitted(Vec::new());
        nothing_staged.staged.clear();
        let mut app = wip_app(nothing_staged);

        let pane = detail_pane(&mut app, 30);

        assert!(
            line_with(&pane, "Staged files")
                .trim_end()
                .ends_with("Staged files  0")
        );
    }

    #[test]
    fn the_wip_row_lists_its_conflicts_first() {
        let conflicts = vec![changed("both.rs", None, Status::Conflicted)];
        let mut app = wip_app(uncommitted(conflicts));

        let pane = detail_pane(&mut app, 30);

        let shown: Vec<&str> = pane.iter().map(|line| line.trim_end()).collect();
        assert_eq!(
            shown[4..8],
            [
                "│ Conflicted files  1",
                "│  C  both.rs",
                "│",
                "│ Unstaged files  2"
            ]
        );
    }

    #[test]
    fn the_wip_row_leaves_out_an_empty_unstaged_list_beside_its_conflicts() {
        let conflicts = vec![changed("both.rs", None, Status::Conflicted)];
        let mut beside_conflicts = uncommitted(conflicts);
        beside_conflicts.unstaged.clear();
        let mut app = wip_app(beside_conflicts);

        let pane = detail_pane(&mut app, 30).join("\n");

        assert!(!pane.contains("Unstaged files"), "{pane}");
    }

    #[test]
    fn the_selected_wip_file_is_highlighted_under_its_section() {
        let mut app = wip_app(uncommitted(Vec::new()));
        app.apply(Action::NextPane, 1);

        app.apply(Action::Move(Motion::Down), 1);

        assert_eq!(style_of(&mut app, "new.rs").bg, Some(theme::SELECTED));
    }

    #[test]
    fn the_selected_wip_file_is_highlighted_under_its_section_below_a_conflict() {
        let conflict = changed("both.rs", None, Status::Modified);
        let mut app = wip_app(uncommitted(vec![conflict]));
        app.apply(Action::NextPane, 1);

        app.apply(Action::Move(Motion::Down), 1);
        app.apply(Action::Move(Motion::Down), 1);

        assert_eq!(style_of(&mut app, "new.rs").bg, Some(theme::SELECTED));
    }

    #[test]
    fn a_detail_that_would_not_read_shows_why() {
        let mut app = detail_app(Err("object not found".to_owned()));

        let pane = detail_pane(&mut app, 30).join("\n");

        assert!(pane.contains("Could not read"), "{pane}");
        assert!(pane.contains("object not found"), "{pane}");
    }

    #[test]
    fn the_selected_file_is_highlighted_while_the_detail_pane_has_the_focus() {
        let mut app = detail_app(Ok(Detail::Commit(detail_commit(), detail_changes())));
        app.apply(Action::NextPane, 1);

        app.apply(Action::Move(Motion::Down), 1);

        assert_eq!(style_of(&mut app, "new.rs").bg, Some(theme::SELECTED));
    }

    /// The style `text` starts with in the detail pane, columns 92 on of a 132-cell
    /// screen.
    fn style_in_the_detail_pane(app: &mut App, text: &str) -> Style {
        let mut terminal = Terminal::new(TestBackend::new(132, 12)).unwrap();
        terminal.draw(|frame| draw(frame, app, NOW_MINUTE)).unwrap();
        let buffer = terminal.backend().buffer();

        let (x, y) = (0..12)
            .find_map(|y| {
                let line: String = (92..132).map(|x| buffer[(x, y)].symbol()).collect();
                line.find(text)
                    .map(|at| (92 + line[..at].chars().count(), y))
            })
            .unwrap_or_else(|| panic!("{text:?} is not in the detail pane"));
        buffer[(u16::try_from(x).unwrap(), y)].style()
    }

    #[test]
    fn the_file_whose_diff_has_the_focus_stays_highlighted_in_the_files() {
        let mut app = diff_app(Ok(sample_diff()));

        assert_eq!(
            style_in_the_detail_pane(&mut app, "app.rs").bg,
            Some(theme::SELECTED)
        );
    }

    #[test]
    fn selecting_the_last_file_scrolls_the_detail_pane_just_far_enough_to_show_it() {
        let mut app = detail_app(Ok(Detail::Commit(detail_commit(), detail_changes())));
        app.apply(Action::NextPane, 1);
        app.apply(Action::Move(Motion::Bottom), 1);

        let pane = detail_pane(&mut app, 10);

        assert_eq!(pane[8].trim_end(), "│  A  README.md");
        assert_eq!(app.detail_offset, 14 - 7);
    }

    #[test]
    fn a_hidden_detail_pane_leaves_the_graph_its_width() {
        let mut app = app();

        let screen = screen(&mut app, 132, 10);

        assert!(screen[1].trim_end().ends_with("SHA"), "{:?}", screen[1]);
    }

    #[test]
    fn the_graph_stops_a_cell_short_of_the_detail_pane() {
        let mut app = detail_app(Err("unread".to_owned()));

        let screen = cells(&mut app, 160, 10);

        let (sha_end, margin, divider) = (&screen[2][118], &screen[2][119], &screen[2][120]);
        assert_eq!(
            (sha_end.as_str(), margin.as_str(), divider.as_str()),
            ("4", " ", "│")
        );
    }

    #[test]
    fn the_focused_detail_pane_shows_its_title_in_the_accent_colour() {
        let mut app = detail_app(Ok(Detail::Commit(detail_commit(), detail_changes())));
        let unfocused = style_of(&mut app, "1234567").fg;

        app.apply(Action::NextPane, 1);

        assert_eq!(unfocused, Some(theme::TEXT_STRONG));
        assert_eq!(style_of(&mut app, "1234567").fg, Some(theme::ACCENT));
    }

    #[test]
    fn with_branch_glyphs_a_ref_rule_runs_into_its_node() {
        let mut app = app();
        app.glyphs = crate::rails::Glyphs::Branch;

        let screen = screen(&mut app, 132, 10);

        assert!(
            line_with(&screen, "main ─").contains("─\u{F5F2}"),
            "{screen:#?}"
        );
    }

    fn diff_line(
        origin: Origin,
        content: &str,
        old_line: Option<u32>,
        new_line: Option<u32>,
    ) -> DiffLine {
        DiffLine {
            origin,
            content: format!("{content}\n").into_bytes(),
            old_line,
            new_line,
        }
    }

    fn sample_diff() -> FileDiff {
        FileDiff {
            binary: false,
            hunks: vec![Hunk {
                header: "@@ -9,3 +9,3 @@ fn main()".to_owned(),
                old_start: 9,
                lines: vec![
                    diff_line(Origin::Context, "let a = 1;", Some(9), Some(9)),
                    diff_line(Origin::Delete, "let b = 2;", Some(10), None),
                    diff_line(Origin::Add, "let b = 3;", None, Some(10)),
                    diff_line(Origin::Context, "\tlet c;", Some(11), Some(11)),
                ],
            }],
        }
    }

    /// The app with the detail of [`detail_changes`] shown and the diff of its first
    /// file, `src/app.rs`, open and focused.
    fn diff_app(read: Result<FileDiff, String>) -> App {
        let mut app = detail_app(Ok(Detail::Commit(detail_commit(), detail_changes())));
        app.apply(Action::NextPane, 1);
        app.apply(Action::Open, 1);
        app.show_diff(
            Changeset::Commit(detail_commit().oid),
            "src/app.rs".into(),
            read,
        );
        app
    }

    #[test]
    fn an_open_diff_takes_the_graphs_place_with_each_line_numbered_on_its_side() {
        let mut app = diff_app(Ok(sample_diff()));

        let screen = screen(&mut app, 132, 12);

        let graph: Vec<String> = screen
            .iter()
            .map(|row| {
                row.chars()
                    .skip(33)
                    .take(58)
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
            })
            .collect();
        assert_eq!(
            graph[1..7],
            [
                " DIFF   M  app.rs src                                 1/3",
                "@@ -9,3 +9,3 @@ fn main()",
                "▎  9  9  let a = 1;",
                "▎ 10     let b = 2;",
                "▎    10  let b = 3;",
                "▎ 11 11      let c;",
            ]
        );
    }

    #[test]
    fn added_and_deleted_lines_are_tinted_as_the_gui_tints_them() {
        let mut app = diff_app(Ok(sample_diff()));

        let added = style_of(&mut app, "let b = 3;");
        let deleted = style_of(&mut app, "let b = 2;");

        assert_eq!(
            (added.bg, deleted.bg),
            (
                Some(theme::over_panel(theme::SUCCESS, 11)),
                Some(theme::over_panel(theme::DANGER, 11))
            )
        );
    }

    #[test]
    fn a_hunk_header_sits_on_the_guis_info_tinted_bar() {
        let mut app = diff_app(Ok(sample_diff()));
        app.apply(Action::Move(Motion::Down), 1);

        let header = style_of(&mut app, "@@ -9,3");

        assert_eq!(header.bg, Some(theme::mix(theme::INFO, theme::RAISED, 6)));
    }

    #[test]
    fn the_line_under_the_diffs_cursor_is_drawn_selected() {
        let mut app = diff_app(Ok(sample_diff()));

        app.apply(Action::Move(Motion::Down), 1);

        assert_eq!(style_of(&mut app, "let a = 1;").bg, Some(theme::SELECTED));
    }

    /// The style of the graph pane's last column on the row that shows `text`.
    fn style_at_the_graph_panes_edge(app: &mut App, text: &str) -> Style {
        let mut terminal = Terminal::new(TestBackend::new(132, 12)).unwrap();
        terminal.draw(|frame| draw(frame, app, NOW_MINUTE)).unwrap();
        let buffer = terminal.backend().buffer();

        let row = (0..12)
            .find(|&y| {
                let line: String = (0..132).map(|x| buffer[(x, y)].symbol()).collect();
                line.contains(text)
            })
            .unwrap_or_else(|| panic!("{text:?} is not on the screen"));
        buffer[(90, row)].style()
    }

    #[test]
    fn an_added_lines_tint_runs_the_width_of_the_pane() {
        let mut app = diff_app(Ok(sample_diff()));

        let edge = style_at_the_graph_panes_edge(&mut app, "let b = 3;");

        assert_eq!(edge.bg, Some(theme::over_panel(theme::SUCCESS, 11)));
    }

    #[test]
    fn a_hunk_headers_bar_runs_the_width_of_the_pane() {
        let mut app = diff_app(Ok(sample_diff()));
        app.apply(Action::Move(Motion::Down), 1);

        let edge = style_at_the_graph_panes_edge(&mut app, "@@ -9,3");

        assert_eq!(edge.bg, Some(theme::mix(theme::INFO, theme::RAISED, 6)));
    }

    /// A diff of one hunk holding `lines`, each a context line numbered from 1.
    fn context_diff(lines: &[&str]) -> FileDiff {
        FileDiff {
            binary: false,
            hunks: vec![Hunk {
                header: "@@ -1 +1 @@".to_owned(),
                old_start: 1,
                lines: (1..)
                    .zip(lines)
                    .map(|(number, content)| {
                        diff_line(Origin::Context, content, Some(number), Some(number))
                    })
                    .collect(),
            }],
        }
    }

    /// The graph pane's columns of a 132-cell screen.
    fn graph_pane(app: &mut App, height: u16) -> Vec<String> {
        cells(app, 132, height)
            .into_iter()
            .map(|row| row[33..91].concat())
            .collect()
    }

    #[test]
    fn the_diff_title_is_accented_while_the_diff_has_the_focus() {
        let mut app = diff_app(Ok(sample_diff()));

        assert_eq!(style_of(&mut app, "DIFF").fg, Some(theme::ACCENT));
    }

    #[test]
    fn a_file_name_too_long_for_the_diff_title_ends_before_its_position() {
        let mut app = detail_app(Ok(Detail::Commit(
            detail_commit(),
            Changes {
                files: vec![changed(
                    &format!("{}/name.rs", "directory".repeat(8)),
                    None,
                    Status::Modified,
                )],
                insertions: 1,
                deletions: 0,
            },
        )));
        app.apply(Action::NextPane, 1);
        app.apply(Action::Open, 1);

        let pane = graph_pane(&mut app, 12);

        assert!(pane[1].ends_with("… 1/1 "), "{:?}", pane[1]);
    }

    #[test]
    fn a_line_too_long_for_the_pane_ends_at_its_edge() {
        let mut app = diff_app(Ok(context_diff(&[&"x".repeat(100)])));

        let pane = graph_pane(&mut app, 12);

        assert!(pane[3].ends_with("x…"), "{:?}", pane[3]);
    }

    #[test]
    fn tabs_advance_to_the_next_stop_of_four_columns() {
        let mut app = diff_app(Ok(context_diff(&["ab\tc\t\td"])));

        let pane = graph_pane(&mut app, 12);

        assert!(pane[3].contains("  ab  c       d"), "{:?}", pane[3]);
    }

    #[test]
    fn the_missing_newline_note_is_muted_beside_the_files_own_lines() {
        let mut diff = context_diff(&["let a = 1;"]);
        diff.hunks[0].lines.push(diff_line(
            Origin::NoNewline,
            "\\ No newline at end of file",
            None,
            None,
        ));
        let mut app = diff_app(Ok(diff));

        let colours = (
            style_of(&mut app, "No newline").fg,
            style_of(&mut app, "let a = 1;").fg,
        );

        assert_eq!(colours, (Some(theme::TEXT_MUTED), Some(theme::TEXT_STRONG)));
    }

    #[test]
    fn the_next_hunk_puts_its_header_on_the_panes_top_row() {
        let mut diff = sample_diff();
        let mut second = diff.hunks[0].clone();
        second.header = "@@ -40,3 +40,3 @@ fn second()".to_owned();
        second.lines = [second.lines.clone(), second.lines.clone(), second.lines].concat();
        diff.hunks.push(second);
        let mut app = diff_app(Ok(diff));

        app.apply(Action::NextHunk, 1);
        let pane = graph_pane(&mut app, 12);

        assert!(pane[2].starts_with("@@ -40,3"), "{pane:?}");
    }

    #[test]
    fn the_key_list_shows_over_the_panes() {
        let mut app = app();
        app.apply(Action::Help, 1);

        let screen = screen(&mut app, 132, 30);

        assert!(line_with(&screen, "J/K").contains("next or previous file"));
    }

    #[test]
    fn the_diff_header_counts_which_file_it_shows() {
        let mut app = diff_app(Ok(sample_diff()));
        app.apply(Action::NextFile, 1);

        let pane = graph_pane(&mut app, 12);

        assert!(pane[1].ends_with(" 2/3 "), "{:?}", pane[1]);
    }

    #[test]
    fn a_binary_file_is_named_as_one_in_place_of_its_lines() {
        let mut app = diff_app(Ok(FileDiff {
            binary: true,
            hunks: Vec::new(),
        }));

        let screen = screen(&mut app, 132, 12);

        assert!(line_with(&screen, "Binary file").contains("Binary file"));
    }

    #[test]
    fn an_open_diff_tells_how_to_go_back() {
        let mut app = diff_app(Ok(sample_diff()));

        let screen = screen(&mut app, 132, 12);

        assert!(screen[11].contains("esc back"), "{:?}", screen[11]);
    }

    #[test]
    fn the_cursor_on_the_diffs_last_line_shows_it_at_the_bottom() {
        let mut app = diff_app(Ok(sample_diff()));
        app.apply(Action::Move(Motion::Bottom), 1);

        let screen = screen(&mut app, 132, 6);

        assert!(screen[4].contains("let c;"), "{screen:?}");
    }
}
