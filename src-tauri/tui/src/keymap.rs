//! What each key does: the one map from a key to an [`Action`], which the terminal's
//! loop and the tests both press keys through.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Rect;

use crate::app::{Action, App, Job, Motion};
use crate::ui;

/// Applies what `key` does to `app`, drawn in `area`, which sets how far a page moves,
/// and returns the job it asks of the loop, if it asks one.
///
/// A key's release changes nothing, a key typed into the search prompt is text, and a
/// key that does nothing else closes the key list, which says any key closes it.
pub(crate) fn press(app: &mut App, key: KeyEvent, area: Rect) -> Option<Job> {
    if key.kind != KeyEventKind::Press {
        return None;
    }
    let pressed = if app.prompt().is_some() {
        prompt_action(key)
    } else {
        action(key)
    };

    let Some(action) = pressed else {
        app.dismiss_help();
        return None;
    };
    let page = ui::page(area, app);

    app.apply(action, page)
}

#[must_use]
pub(crate) const fn action(key: KeyEvent) -> Option<Action> {
    let held = key.modifiers.difference(KeyModifiers::SHIFT);

    if held.is_empty() {
        return unmodified(key.code);
    }

    if held.difference(KeyModifiers::CONTROL).is_empty() {
        return with_control(key.code);
    }

    None
}

const fn with_control(code: KeyCode) -> Option<Action> {
    match code {
        KeyCode::Char('c') => Some(Action::Quit),
        KeyCode::Char('d') => Some(Action::HalfPageDown),
        KeyCode::Char('u') => Some(Action::HalfPageUp),
        _ => None,
    }
}

const fn unmodified(code: KeyCode) -> Option<Action> {
    match code {
        KeyCode::Char('q') => Some(Action::Close),
        KeyCode::Char('Q') => Some(Action::Quit),
        KeyCode::Char('?') => Some(Action::Help),
        KeyCode::Char('/') => Some(Action::Find),
        KeyCode::Char('n') => Some(Action::NextMatch),
        KeyCode::Char('N') => Some(Action::PreviousMatch),
        KeyCode::Char('R') => Some(Action::Refresh),
        KeyCode::Esc => Some(Action::Back),
        KeyCode::Char('j') | KeyCode::Down => Some(Action::Move(Motion::Down)),
        KeyCode::Char('k') | KeyCode::Up => Some(Action::Move(Motion::Up)),
        KeyCode::Char('J') => Some(Action::NextFile),
        KeyCode::Char('K') => Some(Action::PreviousFile),
        KeyCode::Char('}') => Some(Action::NextHunk),
        KeyCode::Char('{') => Some(Action::PreviousHunk),
        KeyCode::Char('h') | KeyCode::Left => Some(Action::FocusLeft),
        KeyCode::Char('l') | KeyCode::Right => Some(Action::FocusRight),
        KeyCode::Char('g') | KeyCode::Home => Some(Action::Move(Motion::Top)),
        KeyCode::Char('G') | KeyCode::End => Some(Action::Move(Motion::Bottom)),
        KeyCode::PageDown => Some(Action::Move(Motion::PageDown)),
        KeyCode::PageUp => Some(Action::Move(Motion::PageUp)),
        KeyCode::Tab => Some(Action::NextPane),
        KeyCode::BackTab => Some(Action::PreviousPane),
        KeyCode::Enter => Some(Action::Open),
        KeyCode::Char('e') => Some(Action::Edit),
        KeyCode::Char('s') => Some(Action::Stage),
        KeyCode::Char('u') => Some(Action::Unstage),
        KeyCode::Char('[') => Some(Action::ToggleSidebar),
        KeyCode::Char(']') => Some(Action::ToggleDetail),
        _ => None,
    }
}

/// What `key` does while the search prompt is open: a character types itself and
/// backspace erases one, and every other key does what it does anywhere.
#[must_use]
pub(crate) const fn prompt_action(key: KeyEvent) -> Option<Action> {
    match key.code {
        KeyCode::Char(character) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
            Some(Action::Type(character))
        }
        KeyCode::Backspace => Some(Action::Erase),
        _ => action(key),
    }
}

#[cfg(test)]
mod tests;
