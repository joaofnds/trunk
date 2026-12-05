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
pub fn press(app: &mut App, key: KeyEvent, area: Rect) -> Option<Job> {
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
pub const fn action(key: KeyEvent) -> Option<Action> {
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
pub const fn prompt_action(key: KeyEvent) -> Option<Action> {
    match key.code {
        KeyCode::Char(character) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
            Some(Action::Type(character))
        }
        KeyCode::Backspace => Some(Action::Erase),
        _ => action(key),
    }
}

#[cfg(test)]
mod tests {
    use crate::app::{Action, Motion};
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    use super::{action, prompt_action};

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn plain(character: char) -> KeyEvent {
        key(KeyCode::Char(character))
    }

    fn shifted(character: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(character), KeyModifiers::SHIFT)
    }

    fn control(character: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(character), KeyModifiers::CONTROL)
    }

    fn alt(character: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(character), KeyModifiers::ALT)
    }

    macro_rules! key_cases {
        ($($name:ident: $key:expr => $action:expr,)*) => {$(
            #[test]
            fn $name() {
                assert_eq!(action($key), $action);
            }
        )*};
    }

    key_cases! {
        esc_is_back: key(KeyCode::Esc) => Some(Action::Back),
        q_is_close: plain('q') => Some(Action::Close),
        capital_q_is_quit: shifted('Q') => Some(Action::Quit),
        ctrl_c_is_quit: control('c') => Some(Action::Quit),
        a_plain_c_is_nothing: plain('c') => None,
        ctrl_d_is_half_a_page_down: control('d') => Some(Action::HalfPageDown),
        ctrl_u_is_half_a_page_up: control('u') => Some(Action::HalfPageUp),
        a_plain_d_is_nothing: plain('d') => None,
        s_is_stage: plain('s') => Some(Action::Stage),
        u_is_unstage: plain('u') => Some(Action::Unstage),
        h_is_focus_left: plain('h') => Some(Action::FocusLeft),
        the_left_arrow_is_focus_left: key(KeyCode::Left) => Some(Action::FocusLeft),
        l_is_focus_right: plain('l') => Some(Action::FocusRight),
        the_right_arrow_is_focus_right: key(KeyCode::Right) => Some(Action::FocusRight),
        capital_j_is_next_file: shifted('J') => Some(Action::NextFile),
        capital_k_is_previous_file: shifted('K') => Some(Action::PreviousFile),
        a_closing_brace_is_next_hunk: shifted('}') => Some(Action::NextHunk),
        an_opening_brace_is_previous_hunk: shifted('{') => Some(Action::PreviousHunk),
        j_is_down: plain('j') => Some(Action::Move(Motion::Down)),
        the_down_arrow_is_down: key(KeyCode::Down) => Some(Action::Move(Motion::Down)),
        k_is_up: plain('k') => Some(Action::Move(Motion::Up)),
        the_up_arrow_is_up: key(KeyCode::Up) => Some(Action::Move(Motion::Up)),
        g_is_top: plain('g') => Some(Action::Move(Motion::Top)),
        home_is_top: key(KeyCode::Home) => Some(Action::Move(Motion::Top)),
        capital_g_is_bottom: shifted('G') => Some(Action::Move(Motion::Bottom)),
        end_is_bottom: key(KeyCode::End) => Some(Action::Move(Motion::Bottom)),
        page_down_is_page_down: key(KeyCode::PageDown) => Some(Action::Move(Motion::PageDown)),
        page_up_is_page_up: key(KeyCode::PageUp) => Some(Action::Move(Motion::PageUp)),
        tab_is_next_pane: key(KeyCode::Tab) => Some(Action::NextPane),
        back_tab_is_previous_pane: key(KeyCode::BackTab) => Some(Action::PreviousPane),
        enter_is_open: key(KeyCode::Enter) => Some(Action::Open),
        an_opening_bracket_toggles_the_sidebar: plain('[') => Some(Action::ToggleSidebar),
        a_closing_bracket_toggles_the_detail: plain(']') => Some(Action::ToggleDetail),
        e_is_edit: plain('e') => Some(Action::Edit),
        capital_r_is_refresh: shifted('R') => Some(Action::Refresh),
        a_slash_is_find: plain('/') => Some(Action::Find),
        n_is_next_match: plain('n') => Some(Action::NextMatch),
        capital_n_is_previous_match: shifted('N') => Some(Action::PreviousMatch),
        a_question_mark_is_help: shifted('?') => Some(Action::Help),
        a_shifted_arrow_is_the_arrow: KeyEvent::new(KeyCode::Down, KeyModifiers::SHIFT) => Some(Action::Move(Motion::Down)),
        ctrl_s_is_nothing: control('s') => None,
        alt_s_is_nothing: alt('s') => None,
        ctrl_with_an_arrow_is_nothing: KeyEvent::new(KeyCode::Down, KeyModifiers::CONTROL) => None,
        ctrl_alt_d_is_nothing: KeyEvent::new(KeyCode::Char('d'), KeyModifiers::CONTROL | KeyModifiers::ALT) => None,
    }

    macro_rules! prompt_key_cases {
        ($($name:ident: $key:expr => $action:expr,)*) => {$(
            #[test]
            fn $name() {
                assert_eq!(prompt_action($key), $action);
            }
        )*};
    }

    prompt_key_cases! {
        in_the_prompt_j_types_itself: plain('j') => Some(Action::Type('j')),
        in_the_prompt_capital_n_types_itself: shifted('N') => Some(Action::Type('N')),
        in_the_prompt_a_slash_types_itself: plain('/') => Some(Action::Type('/')),
        in_the_prompt_backspace_erases: key(KeyCode::Backspace) => Some(Action::Erase),
        in_the_prompt_enter_is_open: key(KeyCode::Enter) => Some(Action::Open),
        in_the_prompt_esc_is_back: key(KeyCode::Esc) => Some(Action::Back),
        in_the_prompt_ctrl_c_is_quit: control('c') => Some(Action::Quit),
        in_the_prompt_ctrl_s_is_nothing: control('s') => None,
    }
}
