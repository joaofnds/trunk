//! What the app does each time it wakes: apply the terminal's input, read the repository
//! again when it changed, and draw.
//!
//! `main` keeps only the waiting, so a test drives each wake. The decision record
//! `docs/decisions/2026-12-04-live-refresh-and-the-event-loop.md` says why the loop waits
//! as it does.

use std::io;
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

use crate::app::{App, Notice};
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
    /// The terminal would not draw or say its size.
    Screen(E),
}

impl From<Fault<Self>> for io::Error {
    fn from(fault: Fault<Self>) -> Self {
        match fault {
            Fault::Input(error) | Fault::Screen(error) => error,
        }
    }
}

/// The terminal the app draws on and reads its input from.
pub struct Screen<B: Backend, I> {
    pub terminal: Terminal<B>,
    pub input: I,
    /// Sends [`Cause::Input`] when `input` has an event ready.
    waker: Waker,
}

impl<B, I> Screen<B, I>
where
    B: Backend,
    I: Stream<Item = io::Result<Event>> + Unpin,
{
    /// The screen drawing on `terminal` and reading `input`, which tells `wake` when it
    /// has input ready.
    pub fn new(terminal: Terminal<B>, input: I, wake: Sender<Cause>) -> Self {
        Self {
            terminal,
            input,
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
        for cause in causes {
            match cause {
                Cause::Input => {}
                Cause::Watch(Report::Changed) => changed = true,
                Cause::Watch(Report::Unavailable(error)) => {
                    app.note(Notice::NotFollowing(error.to_string()));
                }
            }
        }

        self.apply_input(app)?;
        if app.quit {
            return Ok(Next::Quit);
        }
        if changed {
            repo.refresh(app);
        }

        repo.show_wanted(app);
        self.terminal
            .draw(|frame| ui::draw(frame, app, clock::minute_of(since_epoch)))
            .map_err(Fault::Screen)?;

        Ok(Next::WaitAtMost(clock::until_next_minute(since_epoch)))
    }

    /// Applies each event the input has ready, taking the next only once the last is
    /// applied: crossterm's stream starts reading the terminal when a take finds nothing
    /// ready, and a key that hands the terminal to another program needs no read
    /// pending.
    fn apply_input(&mut self, app: &mut App) -> Result<(), Fault<B::Error>> {
        let mut context = Context::from_waker(&self.waker);

        while !app.quit
            && let Poll::Ready(Some(event)) = Pin::new(&mut self.input).poll_next(&mut context)
        {
            if let Event::Key(key) = event.map_err(Fault::Input)? {
                let size = self.terminal.size().map_err(Fault::Screen)?;
                keymap::press(app, key, Rect::new(0, 0, size.width, size.height));
            }
        }

        Ok(())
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
    let first = causes.recv_timeout(timeout).ok();

    first.into_iter().chain(causes.try_iter()).collect()
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::sync::mpsc::{self, Receiver};
    use std::time::Duration;

    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use tempfile::TempDir;

    use super::{Cause, Fault, Next, Screen};
    use crate::app::App;
    use crate::fixture::{commit_files, fixture};
    use crate::keyboard::Keyboard;
    use crate::loader;

    /// When the fixture's commits were made, in seconds since the epoch.
    const COMMITTED: u64 = 90_000;

    fn opened() -> (TempDir, App, loader::Repo) {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("a.txt", Some("a\n"))], "first");
        let (app, shown) = loader::open(dir.path()).unwrap();

        (dir, app, shown)
    }

    fn screen() -> (Screen<TestBackend, Keyboard>, Receiver<Cause>) {
        let (wake, causes) = mpsc::channel();
        let terminal = Terminal::new(TestBackend::new(200, 20)).unwrap();

        (Screen::new(terminal, Keyboard::default(), wake), causes)
    }

    fn shows(screen: &Screen<TestBackend, Keyboard>, text: &str) -> bool {
        let buffer = screen.terminal.backend().buffer();
        (0..buffer.area.height).any(|y| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
                .contains(text)
        })
    }

    #[test]
    fn a_quit_takes_none_of_the_input_typed_after_it() {
        let (_dir, mut app, mut shown) = opened();
        let (mut screen, _causes) = screen();
        screen.input.type_keys("qj");

        let next = screen.wake(&mut app, &mut shown, Vec::new(), Duration::ZERO);

        assert!(
            matches!(next, Ok(Next::Quit)) && screen.input.untaken() == 1,
            "{next:?}"
        );
    }

    #[test]
    fn after_drawing_the_loop_waits_for_the_next_minute_at_most() {
        let (_dir, mut app, mut shown) = opened();
        let (mut screen, _causes) = screen();

        let next = screen.wake(
            &mut app,
            &mut shown,
            Vec::new(),
            Duration::from_millis(125_500),
        );

        assert!(
            matches!(next, Ok(Next::WaitAtMost(wait)) if wait == Duration::from_millis(54_500)),
            "{next:?}"
        );
    }

    #[test]
    fn input_that_will_not_read_stops_the_loop_with_its_error() {
        let (_dir, mut app, mut shown) = opened();
        let (mut screen, _causes) = screen();
        screen
            .input
            .fail(io::Error::other("the terminal went away"));

        let next = screen.wake(&mut app, &mut shown, Vec::new(), Duration::ZERO);

        assert!(
            matches!(&next, Err(Fault::Input(error)) if error.to_string() == "the terminal went away"),
            "{next:?}"
        );
    }

    #[test]
    fn the_rows_are_dated_by_the_time_of_the_wake() {
        let (_dir, mut app, mut shown) = opened();
        let (mut screen, _causes) = screen();

        screen
            .wake(
                &mut app,
                &mut shown,
                Vec::new(),
                Duration::from_secs(COMMITTED + 3 * 3_600),
            )
            .unwrap();

        assert!(shows(&screen, "3h ago"), "{:?}", screen.terminal.backend());
    }

    #[test]
    fn the_input_waker_tells_the_loop_that_input_is_ready() {
        let (screen, causes) = screen();

        screen.waker.wake_by_ref();

        assert!(matches!(causes.try_recv(), Ok(Cause::Input)));
    }

    mod woken {
        use std::sync::mpsc;
        use std::time::Duration;

        use super::super::{Cause, woken};

        #[test]
        fn every_cause_already_sent_is_taken_at_once() {
            let (wake, causes) = mpsc::channel();
            wake.send(Cause::Input).unwrap();
            wake.send(Cause::Input).unwrap();

            let taken = woken(&causes, Duration::MAX);

            assert_eq!(taken.len(), 2);
        }

        #[test]
        fn nothing_is_taken_when_no_cause_arrives_in_time() {
            let (_wake, causes) = mpsc::channel();

            let taken = woken(&causes, Duration::ZERO);

            assert!(taken.is_empty());
        }
    }
}
