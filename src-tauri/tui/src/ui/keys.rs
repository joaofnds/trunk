//! The list of every key, drawn over the panes while `?` has it open.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph};

use super::cells;
use crate::theme;

/// Each key and what it does, in the order a newcomer needs them.
const KEYS: &[(&str, &str)] = &[
    ("j/k ↓/↑", "move, or scroll the diff"),
    ("g/G", "first or last"),
    ("ctrl-d/u", "half a page down or up"),
    ("PgDn/PgUp", "a page down or up"),
    ("enter", "from a commit to its files to a diff"),
    ("esc", "back out one level"),
    ("J/K", "next or previous file"),
    ("}/{", "next or previous hunk"),
    ("h/l ←/→", "the pane to the left or right"),
    ("tab/S-tab", "cycle the panes"),
    ("[ ]", "hide the sidebar or the detail"),
    ("q", "back out, and quit from the graph"),
    ("Q ctrl-c", "quit"),
    ("?", "this list; any key closes it"),
];

const KEY_WIDTH: usize = 11;

pub(super) fn draw(frame: &mut Frame<'_>, area: Rect) {
    let key = Style::new()
        .fg(theme::TEXT_STRONG)
        .add_modifier(Modifier::BOLD);
    let meaning = Style::new().fg(theme::TEXT_SUBTLE);
    let lines: Vec<Line<'_>> = KEYS
        .iter()
        .map(|&(keys, does)| {
            let padding = KEY_WIDTH.saturating_sub(cells(keys));
            Line::from(vec![
                Span::styled(format!(" {keys}{} ", " ".repeat(padding)), key),
                Span::styled(does, meaning),
            ])
        })
        .collect();
    let widest = KEYS
        .iter()
        .map(|&(_, does)| KEY_WIDTH + 2 + cells(does))
        .max()
        .unwrap_or(0);

    let popup = centred(area, widest + 3, lines.len() + 2);
    let block = Block::bordered()
        .border_style(Style::new().fg(theme::TEXT_SUBTLE))
        .title(Span::styled(
            " Keys ",
            Style::new().fg(theme::ACCENT).add_modifier(Modifier::BOLD),
        ))
        .style(Style::new().bg(theme::RAISED));
    frame.render_widget(Clear, popup);
    frame.render_widget(Paragraph::new(lines).block(block), popup);
}

/// A `width` by `height` box in the middle of `area`, shrunk to fit it.
fn centred(area: Rect, width: usize, height: usize) -> Rect {
    let width = u16::try_from(width).unwrap_or(u16::MAX).min(area.width);
    let height = u16::try_from(height).unwrap_or(u16::MAX).min(area.height);

    Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    )
}
