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
