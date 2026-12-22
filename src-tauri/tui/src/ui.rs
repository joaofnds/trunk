//! Draws the app: tab bar, sidebar, graph pane or diff, detail pane, key hints, and the
//! list of every key over them when it is open.

use git2::Oid;
use ratatui::Frame;
use ratatui::buffer::CellWidth;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Margin, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use trunk_git::commit::Commit;
use trunk_git::types::{GraphCommit, RefLabel, RefType};
use unicode_segmentation::UnicodeSegmentation;

use crate::app::{App, Entry, Focus, NOT_FOLLOWING, Row, Section};
use crate::detail::{ChangedFile, Changes, Detail, Group, Status, Uncommitted};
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
        Some(Ok(Detail::Commit(commit, changes))) => {
            (short_hash(commit.oid), commit_lines(commit, changes, width))
        }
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
fn short_hash(oid: Oid) -> String {
    let mut hash = oid.to_string();
    hash.truncate(SHA_WIDTH);
    hash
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

    let badge = format!(" {:<2} ", labels::initials(&commit.author.name));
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
        Span::styled(truncate(&commit.author.name, beside), strong()),
    ]));
    for text in [
        commit.author.email.clone(),
        labels::date_time(commit.author.time, commit.author.offset_minutes),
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
fn parent_lines(parents: &[Oid], width: usize) -> Vec<Line<'static>> {
    let label = if parents.len() > 1 {
        "Parents"
    } else {
        "Parent"
    };
    let mut lines = Vec::new();
    let mut spans = vec![Span::styled(label, Style::new().fg(theme::TEXT_SUBTLE))];
    let mut used = label.len();
    for (index, parent) in parents.iter().enumerate() {
        let hash = short_hash(*parent);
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
        used += GAP.len() + hash.len();
        spans.push(Span::styled(hash, style));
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
mod tests;
