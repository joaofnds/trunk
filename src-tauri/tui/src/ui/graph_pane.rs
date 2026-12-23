//! Draws the commit graph: a row's ref, its rails, its message, and who wrote it when.

use ratatui::Frame;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use trunk_git::types::{GraphCommit, RefLabel, RefType};

use super::fit::{cells, fit, truncate};
use super::graph_columns::{Columns, REF_WIDTH, header_line};
use super::regions::Regions;
use super::{GAP, scrolled, selection};
use crate::app::{App, Focus, Row};
use crate::rails::{self, Cell, Glyphs};
use crate::{labels, theme};

pub(super) fn draw(frame: &mut Frame<'_>, app: &mut App, regions: &Regions, now_minute: i64) {
    let (area, header, rows) = (regions.graph, regions.graph_header, regions.graph_rows);
    let height = usize::from(rows.height);
    app.graph.offset = scrolled(app.graph.offset, app.graph.row(), height);

    let rails_width = app.graph.rails_width().max("GRAPH".len());
    let columns = Columns::sized(usize::from(area.width), rails_width);

    frame.render_widget(Paragraph::new(header_line(&columns)), header);

    let lines: Vec<Line<'_>> = (app.graph.offset..app.graph.row_count())
        .take(height)
        .map(|index| {
            let line = graph_line(
                app.graph.row_at(index),
                (app.graph.rails(index), app.glyphs),
                &columns,
                now_minute,
            );
            if index == app.graph.row() {
                line.style(Style::new().bg(selection(app.focus(), Focus::Graph)))
            } else {
                line
            }
        })
        .collect();

    frame.render_widget(Paragraph::new(lines), rows);
}

fn graph_line(
    row: Row<'_>,
    rails: (&[Cell], Glyphs),
    columns: &Columns,
    now_minute: i64,
) -> Line<'static> {
    let spans = match row {
        Row::Wip => wip_spans(rails, columns),
        Row::Commit(commit) => commit_spans(commit, rails, columns, now_minute),
    };

    Line::from(spans)
}

fn wip_spans(rails: (&[Cell], Glyphs), columns: &Columns) -> Vec<Span<'static>> {
    let mut spans = vec![Span::raw(" ".repeat(REF_WIDTH)), Span::raw(GAP)];
    spans.extend(rail_spans(rails, columns.rails, None));
    spans.push(Span::raw(GAP));
    spans.push(Span::styled(
        fit("WIP", columns.message),
        Style::new()
            .fg(theme::TEXT_MUTED)
            .add_modifier(Modifier::ITALIC),
    ));
    spans.push(Span::raw(" ".repeat(columns.trailing())));

    spans
}

fn commit_spans(
    commit: &GraphCommit,
    rails: (&[Cell], Glyphs),
    columns: &Columns,
    now_minute: i64,
) -> Vec<Span<'static>> {
    let label = shown_ref(commit);
    let rule = label.map(|label| (commit.column, label.color_index));

    let mut spans = ref_spans(commit, label);
    spans.extend(rail_spans(rails, columns.rails, rule));
    spans.push(Span::raw(GAP));
    spans.extend(message_spans(commit, columns.message));
    if commit.is_stash {
        // The GUI leaves a stash's author and date blank (`CommitRow.svelte`).
        spans.push(Span::raw(" ".repeat(columns.trailing())));
    } else {
        spans.extend(authorship_spans(commit, columns, now_minute));
    }

    spans
}

/// Who wrote a commit, when, and its short hash, in the columns there is room for.
fn authorship_spans(
    commit: &GraphCommit,
    columns: &Columns,
    now_minute: i64,
) -> Vec<Span<'static>> {
    let muted = Style::new().fg(theme::TEXT_MUTED);

    let mut spans = vec![Span::raw(GAP)];
    spans.extend(author_spans(&commit.author_name, columns.author));
    if let Some(width) = columns.date {
        let age = labels::relative(commit.author_timestamp, now_minute);
        spans.push(Span::raw(GAP));
        spans.push(Span::styled(format!("{age:>width$}"), muted));
    }
    if let Some(width) = columns.sha {
        spans.push(Span::raw(GAP));
        spans.push(Span::styled(fit(&commit.short_oid, width), muted));
    }

    spans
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

/// The ref the GUI's `sortRefs` puts first (`src/lib/graph/ref-pill-data.ts` at 259699f): the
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
