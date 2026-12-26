use std::ffi::OsStr;
use std::io;
use std::os::unix::ffi::OsStrExt;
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

#[derive(Debug)]
pub enum Cause {
    Input,
    Watch(Report),
}

#[derive(Debug)]
pub enum Next {
    Quit,
    WaitAtMost(Duration),
}

#[derive(Debug)]
pub enum Fault<E> {
    Input(io::Error),
    Screen(E),
}

impl From<Fault<Self>> for io::Error {
    fn from(fault: Fault<Self>) -> Self {
        match fault {
            Fault::Input(error) | Fault::Screen(error) => error,
        }
    }
}

pub trait Editor<B: Backend> {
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

pub struct Screen<B: Backend, I, E> {
    terminal: Terminal<B>,
    input: I,
    editor: E,
    waker: Waker,
}

impl<B, I, E> Screen<B, I, E>
where
    B: Backend,
    I: Stream<Item = io::Result<Event>> + Unpin,
    E: Editor<B>,
{
    pub fn new(terminal: Terminal<B>, input: I, editor: E, wake: Sender<Cause>) -> Self {
        Self {
            terminal,
            input,
            editor,
            waker: Waker::from(Arc::new(InputReady(wake))),
        }
    }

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

    fn edit(
        &mut self,
        app: &mut App,
        workdir: Option<&Path>,
        edit: Edit,
    ) -> Result<(), Fault<B::Error>> {
        let Some(file) = workdir
            .map(|root| root.join(OsStr::from_bytes(edit.path.as_bytes())))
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
    pub(crate) const fn backend(&self) -> &B {
        self.terminal.backend()
    }
}

struct InputReady(Sender<Cause>);

impl Wake for InputReady {
    fn wake(self: Arc<Self>) {
        let _ = self.0.send(Cause::Input);
    }
}

#[must_use]
pub fn woken(causes: &Receiver<Cause>, timeout: Duration) -> Vec<Cause> {
    let first = clock::receive_within(causes, timeout).ok();

    first.into_iter().chain(causes.try_iter()).collect()
}

#[cfg(test)]
mod tests;
