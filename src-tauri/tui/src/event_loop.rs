//! What the app does each time it wakes: apply the terminal's input, read the repository
//! again when it changed, and draw.
//!
//! `main` keeps only the waiting, so a test drives each wake. The decision record
//! `docs/decisions/2026-12-04-terminal-app-live-refresh-and-event-loop.md` says why the loop waits
//! as it does.

use std::io;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};
use std::task::{Context, Poll, Wake, Waker};
use std::time::Duration;

use futures_core::Stream;
use ratatui::Terminal;
use ratatui::backend::Backend;
use ratatui::crossterm::event::Event;
use ratatui::layout::Rect;

use crate::app::{App, Edit, EditorFailure, Job, Notice};
use crate::clock::Minute;
use crate::watch::Report;
use crate::{clock, keymap, loader, ui};

/// What woke the loop.
#[derive(Debug)]
pub enum Cause {
    /// The terminal has input ready.
    Input,
    Watch(Report),
}

/// What the loop does once a wake is over.
#[derive(Debug)]
pub enum Next {
    Quit,
    /// Waits for the next cause, or until this long has passed, when the rows' dates
    /// move on.
    WaitAtMost(Duration),
}

/// Why the loop stopped before the reader quit.
#[derive(Debug)]
pub enum Fault<E> {
    /// The terminal's input would not read.
    Input(io::Error),
    /// The terminal would not draw, say its size, or pass to the editor and back.
    Screen(E),
}

impl From<Fault<Self>> for io::Error {
    fn from(fault: Fault<Self>) -> Self {
        match fault {
            Fault::Input(error) | Fault::Screen(error) => error,
        }
    }
}

/// The editor the screen hands its terminal to.
pub trait Editor<B: Backend> {
    /// Opens `file`, at `line` where one is given, on `backend`'s terminal, and returns
    /// once the editor closes, with how it failed if it did.
    ///
    /// # Errors
    ///
    /// Returns the backend's error when the terminal would not pass to the editor and
    /// back.
    fn open(
        &mut self,
        backend: &mut B,
        file: &Path,
        line: Option<u32>,
    ) -> Result<Result<(), EditorFailure>, B::Error>;
}

/// The terminal the app draws on and reads its input from, and the editor it hands the
/// terminal to.
pub struct Screen<B: Backend, I, E> {
    terminal: Terminal<B>,
    input: I,
    editor: E,
    /// Sends [`Cause::Input`] when `input` has an event ready.
    waker: Waker,
}

impl<B, I, E> Screen<B, I, E>
where
    B: Backend,
    I: Stream<Item = io::Result<Event>> + Unpin,
    E: Editor<B>,
{
    /// The screen drawing on `terminal`, reading `input`, which tells `wake` when it has
    /// input ready, and handing the terminal to `editor`.
    pub fn new(terminal: Terminal<B>, input: I, editor: E, wake: Sender<Cause>) -> Self {
        Self {
            terminal,
            input,
            editor,
            waker: Waker::from(Arc::new(InputReady(wake))),
        }
    }

    /// Takes in what woke the loop, applies the input that is ready, reads the
    /// repository again if it changed, and draws `app` as of `since_epoch`.
    ///
    /// # Errors
    ///
    /// Returns the fault when the terminal's input will not read, or the terminal will
    /// not draw.
    pub fn wake(
        &mut self,
        app: &mut App,
        repo: &mut loader::Repo,
        causes: Vec<Cause>,
        since_epoch: Duration,
    ) -> Result<Next, Fault<B::Error>> {
        let mut changed = false;
        let mut index_changed = false;
        for cause in causes {
            match cause {
                Cause::Input => {}
                Cause::Watch(Report::Changed) => changed = true,
                Cause::Watch(Report::IndexChanged) => index_changed = true,
                Cause::Watch(Report::Unavailable(error)) => {
                    app.stop_following(error.to_string());
                }
            }
        }

        while let Some(job) = self.apply_input(app, repo)? {
            match job {
                Job::Edit(edit) => self.edit(app, repo.workdir(), edit)?,
                Job::Staging(staging) => repo.move_changes(app, staging),
                Job::Refresh => repo.refresh(app),
            }
        }
        if app.quit {
            return Ok(Next::Quit);
        }
        if changed || (index_changed && repo.index_moved()) {
            repo.refresh(app);
        }

        repo.show_wanted(app);
        self.terminal
            .draw(|frame| ui::draw(frame, app, Minute::of(since_epoch)))
            .map_err(Fault::Screen)?;

        Ok(Next::WaitAtMost(clock::until_next_minute(since_epoch)))
    }

    /// Applies each event the input has ready, taking the next only once the last is
    /// applied, until the reader quits or asks for a job, which it returns, so the keys
    /// after it act on what the job leaves: crossterm's stream starts reading the
    /// terminal when a take finds nothing ready, and the editor needs no read pending.
    /// After each key it reads from `repo` what the app then wants shown, so a key typed
    /// ahead acts on the detail and the diff of where the keys before it moved.
    fn apply_input(
        &mut self,
        app: &mut App,
        repo: &loader::Repo,
    ) -> Result<Option<Job>, Fault<B::Error>> {
        let mut context = Context::from_waker(&self.waker);

        while !app.quit
            && let Poll::Ready(Some(event)) = Pin::new(&mut self.input).poll_next(&mut context)
        {
            if let Event::Key(key) = event.map_err(Fault::Input)? {
                let size = self.terminal.size().map_err(Fault::Screen)?;
                let asked = keymap::press(app, key, Rect::new(0, 0, size.width, size.height));
                repo.show_wanted(app);
                if asked.is_some() {
                    return Ok(asked);
                }
            }
        }

        Ok(None)
    }

    /// Hands the terminal to the editor on `edit`'s file in the working tree at `workdir`,
    /// then has the next draw paint every cell over what the editor left, or notes that
    /// the path is no file there, as it never is in a repository without a working tree.
    fn edit(
        &mut self,
        app: &mut App,
        workdir: Option<&Path>,
        edit: Edit,
    ) -> Result<(), Fault<B::Error>> {
        let Some(file) = workdir
            .map(|root| root.join(edit.path.as_path()))
            .filter(|file| file.is_file())
        else {
            app.note(Notice::NotAFile(edit.path));
            return Ok(());
        };

        let closed = self
            .editor
            .open(self.terminal.backend_mut(), &file, edit.line)
            .map_err(Fault::Screen)?;
        if let Err(failure) = closed {
            app.note(Notice::EditorFailed(failure));
        }

        let size = self.terminal.size().map_err(Fault::Screen)?;
        self.terminal
            .resize(Rect::new(0, 0, size.width, size.height))
            .map_err(Fault::Screen)
    }
}

#[cfg(test)]
impl<B: Backend, I, E> Screen<B, I, E> {
    /// The terminal as last drawn.
    pub(crate) const fn backend(&self) -> &B {
        self.terminal.backend()
    }
}

/// Wakes the loop when the terminal has input ready.
struct InputReady(Sender<Cause>);

impl Wake for InputReady {
    fn wake(self: Arc<Self>) {
        let _ = self.0.send(Cause::Input);
    }
}

/// The causes sent before `timeout` ends, waiting for the first: none when it ends first.
#[must_use]
pub fn woken(causes: &Receiver<Cause>, timeout: Duration) -> Vec<Cause> {
    let first = clock::receive_within(causes, timeout).ok();

    first.into_iter().chain(causes.try_iter()).collect()
}

#[cfg(test)]
mod tests;
