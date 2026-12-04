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
    ("j/k ↓/↑", "move"),
    ("g/G", "first or last"),
    ("ctrl-d/u", "half a page down or up"),
    ("PgDn/PgUp", "a page down or up"),
    ("enter", "from a commit to its files to a diff"),
    ("esc", "back out one level"),
    ("J/K", "next or previous file"),
    ("}/{", "next or previous hunk"),
    ("e", "open the file in the editor"),
    (
        "s/u",
        "stage or unstage the file, or the hunk under the cursor",
    ),
    ("/", "find a commit by message, author or SHA"),
    ("n/N", "the next or previous commit found"),
    ("R", "read the repository again"),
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

#[cfg(test)]
mod tests {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::layout::Rect;

    use super::{KEYS, centred, draw};

    #[test]
    fn a_box_sits_in_the_middle_of_an_area_that_starts_away_from_the_origin() {
        let area = Rect::new(10, 20, 100, 30);

        assert_eq!(centred(area, 40, 10), Rect::new(40, 30, 40, 10));
    }

    #[test]
    fn a_box_larger_than_the_area_shrinks_to_fill_it() {
        let area = Rect::new(3, 4, 10, 5);

        assert_eq!(centred(area, 40, 10), area);
    }

    /// The column and row of the first cell drawn as `corner`.
    fn find(rows: &[Vec<String>], corner: &str) -> (usize, usize) {
        rows.iter()
            .enumerate()
            .find_map(|(y, row)| row.iter().position(|cell| cell == corner).map(|x| (x, y)))
            .unwrap()
    }

    #[test]
    fn the_list_is_centred_one_row_a_key_and_as_wide_as_its_longest_line() {
        let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();

        terminal.draw(|frame| draw(frame, frame.area())).unwrap();

        let buffer = terminal.backend().buffer();
        let rows: Vec<Vec<String>> = (0..40)
            .map(|y| {
                (0..120)
                    .map(|x| buffer[(x, y)].symbol().to_owned())
                    .collect()
            })
            .collect();
        let (left, top) = find(&rows, "┌");
        let (right, bottom) = find(&rows, "┘");
        let (width, height) = (right - left + 1, bottom - top + 1);
        let narrowest_padding = rows[top + 1..bottom]
            .iter()
            .map(|row| {
                row[left + 1..right]
                    .iter()
                    .rev()
                    .take_while(|cell| *cell == " ")
                    .count()
            })
            .min();

        assert_eq!(
            (left, top, height - 2, narrowest_padding),
            ((120 - width) / 2, (40 - height) / 2, KEYS.len(), Some(1))
        );
    }
}
