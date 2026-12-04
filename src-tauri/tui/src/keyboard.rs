//! The terminal's input as a test types it.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::io;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll};

use futures_core::Stream;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};

/// Hands each event typed into it to the loop in turn, then has nothing ready, as the
/// terminal does once its input is read. A clone is the same keyboard, so what another
/// program on the terminal sees waiting can be told.
#[derive(Default, Clone)]
pub struct Keyboard {
    typed: Rc<RefCell<VecDeque<io::Result<Event>>>>,
}

impl Keyboard {
    /// Types `keys` in turn, as [`parse`] reads them.
    pub fn type_keys(&self, keys: &str) {
        for key in parse(keys) {
            self.type_key(key);
        }
    }

    pub fn type_key(&self, key: KeyEvent) {
        self.typed.borrow_mut().push_back(Ok(Event::Key(key)));
    }

    /// Makes the next read of the terminal fail with `error`.
    pub fn fail(&self, error: io::Error) {
        self.typed.borrow_mut().push_back(Err(error));
    }

    /// How many typed events the loop has not taken.
    pub fn untaken(&self) -> usize {
        self.typed.borrow().len()
    }
}

impl Stream for Keyboard {
    type Item = io::Result<Event>;

    fn poll_next(self: Pin<&mut Self>, _context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.typed
            .borrow_mut()
            .pop_front()
            .map_or(Poll::Pending, |event| Poll::Ready(Some(event)))
    }
}

/// The keys `keys` names in turn: each character is its key, and `<enter>`, `<esc>` and
/// `<c-d>` name the others.
pub fn parse(keys: &str) -> Vec<KeyEvent> {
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
