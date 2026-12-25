//! The terminal's input as a test types it.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::io;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use futures_core::Stream;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};

/// Hands each event typed into it to the loop in turn, then has nothing ready, as the
/// terminal does once its input is read, and wakes whoever found nothing ready when the
/// next event is typed. A clone is the same keyboard, so what another program on the
/// terminal sees waiting can be told.
#[derive(Default, Clone)]
pub(crate) struct Keyboard(Rc<RefCell<Typed>>);

#[derive(Default)]
struct Typed {
    events: VecDeque<io::Result<Event>>,
    waiting: Option<Waker>,
}

impl Keyboard {
    /// Types `keys` in turn, as [`parse`] reads them.
    pub(crate) fn type_keys(&self, keys: &str) {
        for key in parse(keys) {
            self.type_key(key);
        }
    }

    pub(crate) fn type_key(&self, key: KeyEvent) {
        self.arrive(Ok(Event::Key(key)));
    }

    /// Makes the next read of the terminal fail with `error`.
    pub(crate) fn fail(&self, error: io::Error) {
        self.arrive(Err(error));
    }

    /// How many typed events the loop has not taken.
    pub(crate) fn untaken(&self) -> usize {
        self.0.borrow().events.len()
    }

    fn arrive(&self, event: io::Result<Event>) {
        let waiting = {
            let mut typed = self.0.borrow_mut();
            typed.events.push_back(event);
            typed.waiting.take()
        };

        if let Some(waker) = waiting {
            waker.wake();
        }
    }
}

impl Stream for Keyboard {
    type Item = io::Result<Event>;

    fn poll_next(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let mut typed = self.0.borrow_mut();
        if let Some(event) = typed.events.pop_front() {
            return Poll::Ready(Some(event));
        }

        typed.waiting = Some(context.waker().clone());
        Poll::Pending
    }
}

/// The keys `keys` names in turn: each character is its key, and `<enter>`, `<esc>` and
/// `<c-d>` name the others.
pub(crate) fn parse(keys: &str) -> Vec<KeyEvent> {
    let mut events = Vec::new();
    let mut rest = keys;
    while let Some(character) = rest.chars().next() {
        let named = [
            ("<enter>", KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)),
            ("<esc>", KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)),
            (
                "<c-d>",
                KeyEvent::new(KeyCode::Char('d'), KeyModifiers::CONTROL),
            ),
        ]
        .into_iter()
        .find(|(name, _)| rest.starts_with(name));
        if let Some((name, event)) = named {
            events.push(event);
            rest = &rest[name.len()..];
        } else {
            let modifiers = if character.is_uppercase() {
                KeyModifiers::SHIFT
            } else {
                KeyModifiers::NONE
            };
            events.push(KeyEvent::new(KeyCode::Char(character), modifiers));
            rest = &rest[character.len_utf8()..];
        }
    }

    events
}
