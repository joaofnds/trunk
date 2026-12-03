//! Draws the app: tab bar, sidebar, graph pane and key hints.

use ratatui::Frame;
use ratatui::buffer::CellWidth;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use trunk_git::types::{GraphCommit, RefLabel, RefType};
use unicode_segmentation::UnicodeSegmentation;

use crate::app::{App, Entry, Focus, Row, Section};
use crate::rails::{self, Cell};
use crate::{labels, theme};

const WIDE_TERMINAL: u16 = 120;
const WIDE_SIDEBAR: u16 = 32;
const NARROW_SIDEBAR: u16 = 24;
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
    hints: Rect,
}

impl Regions {
    fn of(area: Rect, sidebar_shown: bool) -> Self {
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
        let [sidebar, divider, graph] = Layout::horizontal([
            Constraint::Length(sidebar_width),
            Constraint::Length(u16::from(sidebar_shown)),
            Constraint::Min(0),
        ])
        .areas(body);
        let [graph_header, graph_rows] =
            Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(graph);

        Self {
            tabs,
            sidebar,
            divider,
            graph,
            graph_header,
            graph_rows,
            hints,
        }
    }
}

/// How many rows a page is in `app`'s focused pane on a screen of `area`: the rows it
/// shows.
#[must_use]
pub fn page(area: Rect, app: &App) -> usize {
    let regions = Regions::of(area, app.sidebar_shown());
    let pane = match app.focus {
        Focus::Sidebar => regions.sidebar,
        Focus::Graph => regions.graph_rows,
    };

    usize::from(pane.height)
}

/// Draws `app`, dating commits relative to `now_minute` (minutes since the epoch).
pub fn draw(frame: &mut Frame<'_>, app: &mut App, now_minute: i64) {
    let area = frame.area();
    frame.render_widget(Block::new().style(Style::new().bg(theme::PANEL)), area);
    let regions = Regions::of(area, app.sidebar_shown());

    draw_tabs(frame, app, regions.tabs);
    if app.sidebar_shown() {
        draw_sidebar(frame, app, regions.sidebar);
        draw_divider(frame, regions.divider);
    }
    draw_graph(frame, app, &regions, now_minute);
    draw_hints(frame, app, regions.hints);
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

fn draw_hints(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let key = Style::new()
        .fg(theme::TEXT_MUTED)
        .add_modifier(Modifier::BOLD);
    let words = Style::new().fg(theme::TEXT_SUBTLE);
    let mut spans = vec![Span::raw(" ")];
    for (keys, meaning) in [
        ("j/k", "move"),
        ("tab", "pane"),
        ("[", "sidebar"),
        ("enter", "open"),
        ("g/G", "top/bottom"),
        ("q", "quit"),
    ] {
        spans.push(Span::styled(keys, key));
        spans.push(Span::styled(format!(" {meaning}   "), words));
    }
    let noun = if app.commit_count() == 1 {
        "commit"
    } else {
        "commits"
    };
    let count = Line::styled(format!("{} {noun} ", app.commit_count()), words).right_aligned();

    let bar = Style::new().bg(theme::RAISED);
    frame.render_widget(Paragraph::new(Line::from(spans)).style(bar), area);
    frame.render_widget(Paragraph::new(count), area);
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
            let line = graph_line(app.row(index), app.rails(index), &columns, now_minute);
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

fn graph_line(row: Row<'_>, rails: &[Cell], columns: &Columns, now_minute: i64) -> Line<'static> {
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
/// the node carry the ref's rule through to it.
fn rail_spans(rails: &[Cell], width: usize, rule: Option<(usize, usize)>) -> Vec<Span<'static>> {
    let mut spans: Vec<Span<'static>> = rails
        .iter()
        .enumerate()
        .map(|(x, cell)| match rule {
            Some((column, color)) if x < rails::lane_x(column) && cell.glyph == ' ' => {
                Span::styled("─", Style::new().fg(theme::lane(color)))
            }
            _ => Span::styled(
                cell.glyph.to_string(),
                Style::new().fg(theme::lane(cell.color)),
            ),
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

const fn selection(focus: Focus, pane: Focus) -> Color {
    if matches!(
        (focus, pane),
        (Focus::Graph, Focus::Graph) | (Focus::Sidebar, Focus::Sidebar)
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

/// The cells `text` takes once ratatui draws it.
fn cells(text: &str) -> usize {
    graphemes(text).map(|(_, width)| width).sum()
}

#[cfg(test)]
mod tests {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use trunk_git::types::{GraphCommit, RefLabel, RefType};

    use ratatui::layout::Rect;
    use ratatui::style::Style;

    use super::{draw, page};
    use crate::app::{Action, App};
    use crate::sidebar::{Branch, Head, Refs};
    use crate::theme;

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
            local: vec![Branch {
                name: "main".to_owned(),
                is_head: true,
                tip: Some("c".to_owned()),
                ahead: 0,
                behind: 0,
            }],
            ..Refs::default()
        };

        App::new("trunk".to_owned(), &refs, vec![commit], false)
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
        let graph = page(area, &app);
        app.apply(Action::SwitchFocus, 7);

        assert_eq!((page(area, &app), graph), (8, 7));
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
        app.apply(Action::Bottom, 7);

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
            local: vec![Branch {
                name: "feature".to_owned(),
                is_head: false,
                tip: None,
                ahead: 2,
                behind: 1,
            }],
            ..Refs::default()
        };
        let mut app = App::new("trunk".to_owned(), &refs, Vec::new(), false);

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
            local: vec![Branch {
                name: "feature/notifications-email-digest".to_owned(),
                is_head: false,
                tip: Some("c".to_owned()),
                ahead: 0,
                behind: 0,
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
        let mut terminal = Terminal::new(TestBackend::new(132, 10)).unwrap();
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
}
