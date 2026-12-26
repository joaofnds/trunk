use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

pub(super) fn every_key() -> Vec<KeyEvent> {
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

pub(super) fn find(rows: &[Vec<String>], corner: &str) -> (usize, usize) {
    rows.iter()
        .enumerate()
        .find_map(|(y, row)| row.iter().position(|cell| cell == corner).map(|x| (x, y)))
        .unwrap()
}
