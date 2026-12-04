//! What each key does: the one map from a key to an [`Action`], which the terminal's
//! loop and the tests both press keys through.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Rect;

use crate::app::{Action, App};
use crate::ui;

/// Applies what `key` does to `app`, drawn in `area`, which sets how far a page moves.
/// A key's release changes nothing, and a key that does nothing else closes the key
/// list, which says any key closes it.
pub fn press(app: &mut App, key: KeyEvent, area: Rect) {
    if key.kind != KeyEventKind::Press {
        return;
    }
    match action(key) {
        Some(action) => {
            let page = ui::page(area, app);
            app.apply(action, page);
        }
        None => app.dismiss_help(),
    }
}

#[must_use]
pub const fn action(key: KeyEvent) -> Option<Action> {
    let control = key.modifiers.contains(KeyModifiers::CONTROL);
    match key.code {
        KeyCode::Char('c') if control => Some(Action::Quit),
        KeyCode::Char('d') if control => Some(Action::HalfPageDown),
        KeyCode::Char('u') if control => Some(Action::HalfPageUp),
        KeyCode::Char('q') => Some(Action::Close),
        KeyCode::Char('Q') => Some(Action::Quit),
        KeyCode::Char('?') => Some(Action::Help),
        KeyCode::Char('R') => Some(Action::Refresh),
        KeyCode::Esc => Some(Action::Back),
        KeyCode::Char('j') | KeyCode::Down => Some(Action::Down),
        KeyCode::Char('k') | KeyCode::Up => Some(Action::Up),
        KeyCode::Char('J') => Some(Action::NextFile),
        KeyCode::Char('K') => Some(Action::PreviousFile),
        KeyCode::Char('}') => Some(Action::NextHunk),
        KeyCode::Char('{') => Some(Action::PreviousHunk),
        KeyCode::Char('h') | KeyCode::Left => Some(Action::FocusLeft),
        KeyCode::Char('l') | KeyCode::Right => Some(Action::FocusRight),
        KeyCode::Char('g') | KeyCode::Home => Some(Action::Top),
        KeyCode::Char('G') | KeyCode::End => Some(Action::Bottom),
        KeyCode::PageDown => Some(Action::PageDown),
        KeyCode::PageUp => Some(Action::PageUp),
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

#[cfg(test)]
mod tests {
    use crate::app::Action;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    use super::action;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn control(character: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(character), KeyModifiers::CONTROL)
    }

    #[test]
    fn esc_goes_back_rather_than_quitting() {
        assert_eq!(action(key(KeyCode::Esc)), Some(Action::Back));
    }

    #[test]
    fn q_closes_the_view_and_a_capital_q_quits() {
        let actions = (
            action(key(KeyCode::Char('q'))),
            action(KeyEvent::new(KeyCode::Char('Q'), KeyModifiers::SHIFT)),
        );

        assert_eq!(actions, (Some(Action::Close), Some(Action::Quit)));
    }

    #[test]
    fn ctrl_c_quits_and_a_plain_c_does_nothing() {
        let actions = (action(control('c')), action(key(KeyCode::Char('c'))));

        assert_eq!(actions, (Some(Action::Quit), None));
    }

    #[test]
    fn ctrl_d_and_ctrl_u_move_half_a_page_while_a_plain_d_does_nothing_and_a_plain_u_unstages() {
        let actions = [
            action(control('d')),
            action(control('u')),
            action(key(KeyCode::Char('d'))),
            action(key(KeyCode::Char('u'))),
        ];

        assert_eq!(
            actions,
            [
                Some(Action::HalfPageDown),
                Some(Action::HalfPageUp),
                None,
                Some(Action::Unstage)
            ]
        );
    }

    #[test]
    fn h_and_l_or_the_side_arrows_focus_the_pane_beside() {
        let actions = [
            action(key(KeyCode::Char('h'))),
            action(key(KeyCode::Left)),
            action(key(KeyCode::Char('l'))),
            action(key(KeyCode::Right)),
        ];

        assert_eq!(
            actions,
            [
                Some(Action::FocusLeft),
                Some(Action::FocusLeft),
                Some(Action::FocusRight),
                Some(Action::FocusRight)
            ]
        );
    }

    #[test]
    fn capital_j_and_k_step_through_the_files_and_braces_through_the_hunks() {
        let shifted = |character| KeyEvent::new(KeyCode::Char(character), KeyModifiers::SHIFT);
        let actions = [
            action(shifted('J')),
            action(shifted('K')),
            action(shifted('}')),
            action(shifted('{')),
        ];

        assert_eq!(
            actions,
            [
                Some(Action::NextFile),
                Some(Action::PreviousFile),
                Some(Action::NextHunk),
                Some(Action::PreviousHunk)
            ]
        );
    }

    #[test]
    fn the_motion_pane_and_open_keys_each_reach_their_action() {
        let keys = [
            (KeyCode::Char('j'), Action::Down),
            (KeyCode::Down, Action::Down),
            (KeyCode::Char('k'), Action::Up),
            (KeyCode::Up, Action::Up),
            (KeyCode::Char('g'), Action::Top),
            (KeyCode::Home, Action::Top),
            (KeyCode::Char('G'), Action::Bottom),
            (KeyCode::End, Action::Bottom),
            (KeyCode::PageDown, Action::PageDown),
            (KeyCode::PageUp, Action::PageUp),
            (KeyCode::Tab, Action::NextPane),
            (KeyCode::BackTab, Action::PreviousPane),
            (KeyCode::Enter, Action::Open),
            (KeyCode::Char('['), Action::ToggleSidebar),
            (KeyCode::Char(']'), Action::ToggleDetail),
        ];

        let reached: Vec<_> = keys.iter().map(|&(code, _)| action(key(code))).collect();

        let wanted: Vec<_> = keys.iter().map(|&(_, wanted)| Some(wanted)).collect();
        assert_eq!(reached, wanted);
    }

    #[test]
    fn e_edits_the_selected_file() {
        assert_eq!(action(key(KeyCode::Char('e'))), Some(Action::Edit));
    }

    #[test]
    fn a_capital_r_reads_the_repository_again() {
        let capital_r = KeyEvent::new(KeyCode::Char('R'), KeyModifiers::SHIFT);

        assert_eq!(action(capital_r), Some(Action::Refresh));
    }

    #[test]
    fn a_question_mark_lists_the_keys() {
        let question = KeyEvent::new(KeyCode::Char('?'), KeyModifiers::SHIFT);

        assert_eq!(action(question), Some(Action::Help));
    }
}
