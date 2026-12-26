use std::sync::mpsc;
use std::sync::mpsc::Receiver;

use ratatui::Terminal;
use ratatui::backend::TestBackend;

use crate::event_loop::{Cause, Screen};
use crate::fake_editor::FakeEditor;
use crate::keyboard::Keyboard;

pub(super) type TestScreen = Screen<TestBackend, Keyboard, FakeEditor>;

pub(super) fn screen() -> (TestScreen, Keyboard, Receiver<Cause>) {
    let (wake, causes) = mpsc::channel();
    let terminal = Terminal::new(TestBackend::new(200, 20)).unwrap();
    let keyboard = Keyboard::default();
    let editor = FakeEditor::on(keyboard.clone());

    (
        Screen::new(terminal, keyboard.clone(), editor, wake),
        keyboard,
        causes,
    )
}

pub(super) fn shows(screen: &TestScreen, text: &str) -> bool {
    let buffer = screen.backend().buffer();
    (0..buffer.area.height).any(|y| {
        (0..buffer.area.width)
            .map(|x| buffer[(x, y)].symbol())
            .collect::<String>()
            .contains(text)
    })
}
