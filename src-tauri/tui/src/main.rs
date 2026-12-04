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
        loader::show_wanted_detail(repo, app);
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
        KeyCode::Char('d') if control => Some(Action::PageDown),
        KeyCode::Char('u') if control => Some(Action::PageUp),
        KeyCode::Char('q') | KeyCode::Esc => Some(Action::Quit),
        KeyCode::Char('j') | KeyCode::Down => Some(Action::Down),
        KeyCode::Char('k') | KeyCode::Up => Some(Action::Up),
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
