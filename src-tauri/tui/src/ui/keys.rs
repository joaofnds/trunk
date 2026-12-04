//! The list of every key, drawn over the panes while `?` has it open.

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph};

use super::cells;
use crate::theme;

/// Each key and what it does, in the order a newcomer needs them.
const KEYS: &[(&[KeyEvent], &str)] = &[
    (
        &[
            plain('j'),
            plain('k'),
            named(KeyCode::Down),
            named(KeyCode::Up),
        ],
        "move",
    ),
    (
        &[
            plain('g'),
            plain('G'),
            named(KeyCode::Home),
            named(KeyCode::End),
        ],
        "first or last",
    ),
    (&[control('d'), control('u')], "half a page down or up"),
    (
        &[named(KeyCode::PageDown), named(KeyCode::PageUp)],
        "a page down or up",
    ),
    (
        &[named(KeyCode::Enter)],
        "from a commit to its files to a diff",
    ),
    (&[named(KeyCode::Esc)], "back out one level"),
    (&[plain('J'), plain('K')], "next or previous file"),
    (&[plain('}'), plain('{')], "next or previous hunk"),
    (&[plain('e')], "open the file in the editor"),
    (
        &[plain('s'), plain('u')],
        "stage or unstage the file, or the hunk under the cursor",
    ),
    (&[plain('/')], "find a commit by message, author or SHA"),
    (
        &[plain('n'), plain('N')],
        "the next or previous commit found",
    ),
    (&[plain('R')], "read the repository again"),
    (
        &[
            plain('h'),
            plain('l'),
            named(KeyCode::Left),
            named(KeyCode::Right),
        ],
        "the pane to the left or right",
    ),
    (
        &[named(KeyCode::Tab), named(KeyCode::BackTab)],
        "cycle the panes",
    ),
    (&[plain('['), plain(']')], "hide the sidebar or the detail"),
    (&[plain('q')], "back out, and quit from the graph"),
    (&[plain('Q'), control('c')], "quit"),
    (&[plain('?')], "this list; any key closes it"),
];

pub(super) const fn plain(character: char) -> KeyEvent {
    named(KeyCode::Char(character))
}

pub(super) const fn named(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

const fn control(character: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(character), KeyModifiers::CONTROL)
}

/// `keys` as the list writes them, a slash between each.
pub(super) fn spelt(keys: &[KeyEvent]) -> String {
    keys.iter().map(spelling).collect::<Vec<_>>().join("/")
}

fn spelling(key: &KeyEvent) -> String {
    let name = match key.code {
        KeyCode::Down => "↓".to_owned(),
        KeyCode::Up => "↑".to_owned(),
        KeyCode::Left => "←".to_owned(),
        KeyCode::Right => "→".to_owned(),
        KeyCode::PageDown => "PgDn".to_owned(),
        KeyCode::PageUp => "PgUp".to_owned(),
        KeyCode::Enter => "enter".to_owned(),
        KeyCode::Esc => "esc".to_owned(),
        KeyCode::Tab => "tab".to_owned(),
        KeyCode::BackTab => "S-tab".to_owned(),
        code => code.to_string(),
    };

    if key.modifiers.contains(KeyModifiers::CONTROL) {
        format!("ctrl-{name}")
    } else {
        name
    }
}

pub(super) fn draw(frame: &mut Frame<'_>, area: Rect) {
    let key = Style::new()
        .fg(theme::TEXT_STRONG)
        .add_modifier(Modifier::BOLD);
    let meaning = Style::new().fg(theme::TEXT_SUBTLE);
    let labels: Vec<String> = KEYS.iter().map(|&(keys, _)| spelt(keys)).collect();
    let label_width = labels.iter().map(|label| cells(label)).max().unwrap_or(0);
    let lines: Vec<Line<'_>> = labels
        .iter()
        .zip(KEYS)
        .map(|(label, &(_, does))| {
            let padding = label_width - cells(label);
            Line::from(vec![
                Span::styled(format!(" {label}{} ", " ".repeat(padding)), key),
                Span::styled(does, meaning),
            ])
        })
        .collect();
    let widest = KEYS
        .iter()
        .map(|&(_, does)| label_width + 2 + cells(does))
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

    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    use super::{KEYS, centred, draw, spelt};
    use crate::keymap;

    /// Every key a terminal reports without a modifier or with Control alone, which are
    /// the keys the map can bind.
    fn every_key() -> Vec<KeyEvent> {
        let named = [
            KeyCode::Esc,
            KeyCode::Enter,
            KeyCode::Tab,
            KeyCode::BackTab,
            KeyCode::Backspace,
            KeyCode::Delete,
            KeyCode::Insert,
            KeyCode::Up,
            KeyCode::Down,
            KeyCode::Left,
            KeyCode::Right,
            KeyCode::Home,
            KeyCode::End,
            KeyCode::PageUp,
            KeyCode::PageDown,
        ];
        let codes = named
            .into_iter()
            .chain((1..=12).map(KeyCode::F))
            .chain((' '..='~').map(KeyCode::Char));

        codes
            .flat_map(|code| {
                [KeyModifiers::NONE, KeyModifiers::CONTROL]
                    .map(|modifiers| KeyEvent::new(code, modifiers))
            })
            .collect()
    }

    #[test]
    fn every_key_the_list_names_does_something() {
        let listed = KEYS.iter().flat_map(|&(keys, _)| keys);

        let idle: Vec<String> = listed
            .filter(|&&key| keymap::action(key).is_none())
            .map(|key| spelt(std::slice::from_ref(key)))
            .collect();

        assert_eq!(idle, Vec::<String>::new());
    }

    #[test]
    fn every_key_that_does_something_is_in_the_list() {
        let bound = every_key()
            .into_iter()
            .filter(|&key| keymap::action(key).is_some());

        let unlisted: Vec<String> = bound
            .filter(|key| !KEYS.iter().any(|&(keys, _)| keys.contains(key)))
            .map(|key| spelt(&[key]))
            .collect();

        assert_eq!(unlisted, Vec::<String>::new());
    }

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
