//! An editor as a test hands the terminal to it.

use std::convert::Infallible;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;

use ratatui::backend::{Backend, TestBackend};

use crate::app::EditorFailure;
use crate::event_loop::Editor;
use crate::keyboard::Keyboard;

/// A file the editor opened, and how many typed keys were waiting for the app when it
/// did.
#[derive(Debug, PartialEq, Eq)]
pub struct Opened {
    pub file: PathBuf,
    pub line: Option<u32>,
    pub keys_waiting: usize,
}

/// Opens each file and closes at once, leaving its own picture on the terminal as an
/// editor does, and fails when told to.
pub struct FakeEditor {
    keyboard: Keyboard,
    failure: Option<EditorFailure>,
    pub opened: Vec<Opened>,
}

impl FakeEditor {
    /// An editor on the terminal that `keyboard` types into.
    pub const fn on(keyboard: Keyboard) -> Self {
        Self {
            keyboard,
            failure: None,
            opened: Vec::new(),
        }
    }

    /// Makes the next editor opened fail with `failure`.
    pub fn fail_next(&mut self, failure: EditorFailure) {
        self.failure = Some(failure);
    }
}

impl Editor<TestBackend> for FakeEditor {
    fn open(
        &mut self,
        backend: &mut TestBackend,
        file: &Path,
        line: Option<u32>,
    ) -> Result<Result<(), EditorFailure>, Infallible> {
        self.opened.push(Opened {
            file: file.to_owned(),
            line,
            keys_waiting: self.keyboard.untaken(),
        });
        backend.clear()?;

        Ok(self.failure.take().map_or(Ok(()), Err))
    }
}

/// The status of a program that exited with `code`, as wait(2) reports it.
pub fn exited_with(code: i32) -> ExitStatus {
    ExitStatus::from_raw(code << 8)
}
