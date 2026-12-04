use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use git2::Repository;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Rect;
use trunk_tui::app::{Action, App};
use trunk_tui::{loader, terminal, ui};

fn main() -> ExitCode {
    let path = std::env::args_os()
        .nth(1)
        .map_or_else(|| PathBuf::from("."), PathBuf::from);

    let (mut app, repo) = match loader::open(&path) {
        Ok(opened) => opened,
        Err(error) => {
            eprintln!("trunk-tui: {}: {error}", path.display());
            return ExitCode::FAILURE;
        }
    };

    let mut screen = ratatui::init();
    app.glyphs = terminal::detect();
    let result = run(&mut screen, &mut app, &repo);
    ratatui::restore();

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("trunk-tui: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(
    terminal: &mut ratatui::DefaultTerminal,
    app: &mut App,
    repo: &Repository,
) -> std::io::Result<()> {
    while !app.quit {
        loader::show_wanted(repo, app);
        let size = terminal.size()?;
        let page = ui::page(Rect::new(0, 0, size.width, size.height), app);
        terminal.draw(|frame| ui::draw(frame, app, now_minute()))?;

        if let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
            && let Some(action) = action(key)
        {
            app.apply(action, page);
        }
    }

    Ok(())
}

const fn action(key: KeyEvent) -> Option<Action> {
    let control = key.modifiers.contains(KeyModifiers::CONTROL);
    match key.code {
        KeyCode::Char('c') if control => Some(Action::Quit),
        KeyCode::Char('d') if control => Some(Action::HalfPageDown),
        KeyCode::Char('u') if control => Some(Action::HalfPageUp),
        KeyCode::Char('q') => Some(Action::Close),
        KeyCode::Char('Q') => Some(Action::Quit),
        KeyCode::Char('?') => Some(Action::Help),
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
        KeyCode::Char('[') => Some(Action::ToggleSidebar),
        KeyCode::Char(']') => Some(Action::ToggleDetail),
        _ => None,
    }
}

fn now_minute() -> i64 {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());

    i64::try_from(seconds / 60).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use trunk_tui::app::Action;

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
    fn ctrl_d_and_ctrl_u_move_half_a_page_and_a_plain_d_or_u_does_nothing() {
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
                None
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
    fn a_question_mark_lists_the_keys() {
        let question = KeyEvent::new(KeyCode::Char('?'), KeyModifiers::SHIFT);

        assert_eq!(action(question), Some(Action::Help));
    }
}
