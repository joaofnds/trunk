use std::io;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc;

use crossterm::event::EventStream;
use trunk_tui::app::{App, Notice};
use trunk_tui::event_loop::{self, Cause, Next, Screen};
use trunk_tui::terminal_editor::TerminalEditor;
use trunk_tui::{clock, loader, terminal, watch};

fn main() -> ExitCode {
    let path = std::env::args_os()
        .nth(1)
        .map_or_else(|| PathBuf::from("."), PathBuf::from);

    let (mut app, mut repo) = match loader::open(&path) {
        Ok(opened) => opened,
        Err(error) => {
            eprintln!("trunk-tui: {}: {error}", path.display());
            return ExitCode::FAILURE;
        }
    };

    let editor = match TerminalEditor::new(repo.root().to_owned()) {
        Ok(editor) => editor,
        Err(error) => {
            eprintln!("trunk-tui: {error}");
            return ExitCode::FAILURE;
        }
    };

    let screen = ratatui::init();
    app.glyphs = terminal::detect();
    let result = run(screen, editor, &mut app, &mut repo);
    ratatui::restore();

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("trunk-tui: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Wakes the screen, then waits for input, a change to the repository, or the next
/// minute, and wakes it again, until the reader quits.
fn run(
    terminal: ratatui::DefaultTerminal,
    editor: TerminalEditor,
    app: &mut App,
    repo: &mut loader::Repo,
) -> io::Result<()> {
    let (wake, causes) = mpsc::channel();
    let watch_wake = wake.clone();
    let watching = watch::start(repo.root().to_owned(), move |report| {
        if watch_wake.send(Cause::Watch(report)).is_ok() {
            ControlFlow::Continue(())
        } else {
            ControlFlow::Break(())
        }
    });
    if let Err(error) = watching {
        app.note(Notice::NotFollowing(error.to_string()));
    }
    let mut screen = Screen::new(terminal, EventStream::new(), editor, wake);

    let mut woken_by = Vec::new();
    loop {
        match screen.wake(app, repo, woken_by, clock::since_epoch())? {
            Next::Quit => return Ok(()),
            Next::WaitAtMost(timeout) => woken_by = event_loop::woken(&causes, timeout),
        }
    }
}
