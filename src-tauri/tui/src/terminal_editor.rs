//! The reader's editor, run on the app's terminal while the app waits for it.

use std::fs::File;
use std::io::{self, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::path::{Path, PathBuf};
use std::process::ExitStatus;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use git2::Repository;
use ratatui::DefaultTerminal;
use ratatui::backend::{Backend, CrosstermBackend};
use rustix::termios::{self, OptionalActions, Termios};
use signal_hook::consts::{SIGINT, SIGQUIT};
use trunk_git::environment::Environment;

use crate::app::EditorFailure;
use crate::editor::Settings;
use crate::event_loop::Editor;

/// Opens files in the editor git would choose for the repository at its root, and hands
/// the terminal back with the settings the app found it in.
pub struct TerminalEditor {
    root: PathBuf,
    environment: Environment,
    found: Termios,
    /// Whether SIGINT and SIGQUIT end the app. They do but while an editor runs, as git
    /// ignores them while it waits for one, so a Ctrl-C meant for the editor leaves the
    /// app running.
    interrupts_end_the_app: Arc<AtomicBool>,
}

/// Takes the terminal for the app, as `ratatui::init` does, with an editor for the
/// repository at `root` that remembers the terminal's settings from before the app
/// changed them.
///
/// # Errors
///
/// Returns the error when the terminal's settings would not read or the signals would
/// not be handled, and then the terminal is left as it was.
pub fn start(
    root: PathBuf,
    environment: Environment,
) -> io::Result<(DefaultTerminal, TerminalEditor)> {
    let editor = TerminalEditor::new(root, environment)?;

    Ok((ratatui::init(), editor))
}

impl TerminalEditor {
    fn new(root: PathBuf, environment: Environment) -> io::Result<Self> {
        let found = on_the_terminal(|tty| Ok(termios::tcgetattr(tty)?))?;
        let interrupts_end_the_app = Arc::new(AtomicBool::new(true));
        for signal in [SIGINT, SIGQUIT] {
            signal_hook::flag::register_conditional_default(
                signal,
                Arc::clone(&interrupts_end_the_app),
            )?;
        }

        Ok(Self {
            root,
            environment,
            found,
            interrupts_end_the_app,
        })
    }
}

impl<W: Write> Editor<CrosstermBackend<W>> for TerminalEditor {
    fn open(
        &mut self,
        backend: &mut CrosstermBackend<W>,
        file: &Path,
        line: Option<u32>,
    ) -> io::Result<Result<(), EditorFailure>> {
        let settings = Repository::open(&self.root)
            .and_then(|repo| Settings::read(&repo, |name| self.environment.text(name)));
        let mut command = match settings {
            Ok(settings) => settings.chosen().command(file, line),
            Err(error) => return Ok(Err(EditorFailure::Start(error.message().to_owned()))),
        };
        command.current_dir(&self.root);

        backend.show_cursor()?;
        disable_raw_mode()?;
        execute!(backend, LeaveAlternateScreen)?;

        self.interrupts_end_the_app.store(false, Ordering::SeqCst);
        let status = command.status();
        self.interrupts_end_the_app.store(true, Ordering::SeqCst);

        // Now, not after a flush, which would drop the keys typed ahead for the app.
        on_the_terminal(|tty| Ok(termios::tcsetattr(tty, OptionalActions::Now, &self.found)?))?;
        enable_raw_mode()?;
        execute!(backend, EnterAlternateScreen)?;

        Ok(how_it_closed(status))
    }
}

/// How an editor whose run returned `status` closed.
fn how_it_closed(status: io::Result<ExitStatus>) -> Result<(), EditorFailure> {
    match status {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(EditorFailure::Exit(status)),
        Err(error) => Err(EditorFailure::Start(error.to_string())),
    }
}

/// Runs `change` on the terminal crossterm sets raw: standard input when it is a
/// terminal, `/dev/tty` when it is not.
fn on_the_terminal<T>(change: impl FnOnce(BorrowedFd<'_>) -> io::Result<T>) -> io::Result<T> {
    let stdin = rustix::stdio::stdin();
    if termios::isatty(stdin) {
        return change(stdin);
    }

    let tty = File::options()
        .read(true)
        .write(true)
        .open("/dev/tty")
        .map_err(|error| {
            io::Error::new(error.kind(), format!("no terminal to draw on: {error}"))
        })?;

    change(tty.as_fd())
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::os::unix::process::ExitStatusExt;
    use std::process::ExitStatus;

    use super::how_it_closed;
    use crate::app::EditorFailure;
    use crate::fake_editor::exited_with;

    macro_rules! closed_cases {
        ($($name:ident: $status:expr => $closed:expr,)*) => {$(
            #[test]
            fn $name() {
                assert_eq!(how_it_closed($status), $closed);
            }
        )*};
    }

    closed_cases! {
        an_editor_that_exits_with_success_closed_well: Ok(exited_with(0)) => Ok(()),
        an_editor_that_exits_with_a_failure_closed_with_it:
            Ok(exited_with(1)) => Err(EditorFailure::Exit(exited_with(1))),
        an_editor_a_signal_ended_closed_with_it:
            Ok(ExitStatus::from_raw(9)) => Err(EditorFailure::Exit(ExitStatus::from_raw(9))),
        an_editor_that_would_not_start_says_why:
            Err(io::Error::other("no sh")) => Err(EditorFailure::Start("no sh".to_owned())),
    }
}
