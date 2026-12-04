use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use git2::Repository;
use ratatui::crossterm::event::{self, Event};
use ratatui::layout::Rect;
use trunk_tui::app::App;
use trunk_tui::{keymap, loader, terminal, ui};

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
        let area = Rect::new(0, 0, size.width, size.height);
        terminal.draw(|frame| ui::draw(frame, app, now_minute()))?;

        if let Event::Key(key) = event::read()? {
            keymap::press(app, key, area);
        }
    }

    Ok(())
}

fn now_minute() -> i64 {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());

    i64::try_from(seconds / 60).unwrap_or(i64::MAX)
}
