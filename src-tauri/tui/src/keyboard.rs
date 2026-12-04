//! The terminal's input as a test types it.

use std::collections::VecDeque;
use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};

use futures_core::Stream;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};

/// Hands each event typed into it to the loop in turn, then has nothing ready, as the
/// terminal does once its input is read.
#[derive(Default)]
pub struct Keyboard {
    typed: VecDeque<io::Result<Event>>,
}

impl Keyboard {
    /// Types `keys` in turn, as [`parse`] reads them.
    pub fn type_keys(&mut self, keys: &str) {
        for key in parse(keys) {
            self.type_key(key);
        }
    }

    pub fn type_key(&mut self, key: KeyEvent) {
        self.typed.push_back(Ok(Event::Key(key)));
    }

    /// Makes the next read of the terminal fail with `error`.
    pub fn fail(&mut self, error: io::Error) {
        self.typed.push_back(Err(error));
    }

    /// How many typed events the loop has not taken.
    pub fn untaken(&self) -> usize {
        self.typed.len()
    }
}

impl Stream for Keyboard {
    type Item = io::Result<Event>;

    fn poll_next(mut self: Pin<&mut Self>, _context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.typed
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
