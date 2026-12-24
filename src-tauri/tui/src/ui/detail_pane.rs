//! Draws the selected row's detail: a commit's message, author, parents and files, or the
//! working tree's changes.

use git2::Oid;
use ratatui::Frame;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use trunk_git::commit::Commit;
use trunk_git::error::TrunkError;

use super::changed_file::file_line;
use super::fit::{cells, clipped, text_lines, truncate};
use super::graph_columns::SHA_WIDTH;
use super::regions::Regions;
use super::{GAP, selection};
use crate::app::{App, Focus, View};
use crate::detail::{ChangedFile, Changes, Detail, Group, Uncommitted};
use crate::{labels, theme};

/// The selected row's detail, as the GUI's `CommitDetail` lays it out: the short hash in
/// the bar, then the message, the author, the parents and the changed files, scrolled.
pub(super) fn draw(frame: &mut Frame<'_>, app: &mut App, regions: &Regions) {
    let width = usize::from(regions.detail_rows.width);
    let (title, Listing { lines, file_rows }) = match app.detail.read() {
        None => (String::new(), Listing::default()),
        Some(Ok(Detail::Commit(commit, changes))) => {
            (short_hash(commit.oid), commit_lines(commit, changes, width))
        }
        Some(Ok(Detail::Uncommitted(uncommitted))) => {
            ("WIP".to_owned(), uncommitted_lines(uncommitted, width))
        }
        Some(Err(error)) => (String::new(), Listing::of(failure_lines(error, width))),
    };

    let title_colour = if app.focus() == Focus::Detail {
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

    let selected = file_rows.get(app.detail.file()).copied();
    let height = usize::from(regions.detail_rows.height);
    app.detail.offset = selected.map_or(0, |line| {
        let view = View {
            offset: app.detail.offset,
            selected: line,
        };
        view.offset_showing_selection(height)
    });
    let highlight = Style::new().bg(selection(app, Focus::Detail));
    let shown: Vec<Line<'_>> = lines
        .into_iter()
        .enumerate()
        .skip(app.detail.offset)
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

fn failure_lines(error: &TrunkError, width: usize) -> Vec<Line<'static>> {
    let mut lines = text_lines(
        "Could not read the detail",
        width,
        Style::new().fg(theme::DANGER).add_modifier(Modifier::BOLD),
    );
    lines.push(Line::default());
    lines.extend(text_lines(
        &error.message,
        width,
        Style::new().fg(theme::TEXT_MUTED),
    ));

    lines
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
