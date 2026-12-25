use std::cell::RefCell;
use std::convert::Infallible;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;
use std::rc::Rc;

use ratatui::backend::{Backend, TestBackend};

use crate::app::EditorFailure;
use crate::event_loop::Editor;
use crate::keyboard::Keyboard;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Opened {
    pub file: PathBuf,
    pub line: Option<u32>,
    pub keys_waiting: usize,
}

#[derive(Clone)]
pub(crate) struct FakeEditor {
    keyboard: Keyboard,
    runs: Rc<RefCell<Runs>>,
}

#[derive(Default)]
struct Runs {
    failure: Option<EditorFailure>,
    opened: Vec<Opened>,
}

impl FakeEditor {
    pub(crate) fn on(keyboard: Keyboard) -> Self {
        Self {
            keyboard,
            runs: Rc::default(),
        }
    }

    pub(crate) fn fail_next(&self, failure: EditorFailure) {
        self.runs.borrow_mut().failure = Some(failure);
    }

    pub(crate) fn opened(&self) -> Vec<Opened> {
        self.runs.borrow().opened.clone()
    }
}

impl Editor<TestBackend> for FakeEditor {
    fn open(
        &mut self,
        backend: &mut TestBackend,
        file: &Path,
        line: Option<u32>,
    ) -> Result<Result<(), EditorFailure>, Infallible> {
        let mut runs = self.runs.borrow_mut();
        runs.opened.push(Opened {
            file: file.to_owned(),
            line,
            keys_waiting: self.keyboard.untaken(),
        });
        backend.clear()?;

        Ok(runs.failure.take().map_or(Ok(()), Err))
    }
}

/// The status of a program that exited with `code`, as wait(2) reports it.
pub(crate) fn exited_with(code: i32) -> ExitStatus {
    ExitStatus::from_raw(code << 8)
}
