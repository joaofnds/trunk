use std::cell::{Cell, RefCell};
use std::fs::File;
use std::io::Read;
use std::path::PathBuf;

use super::waiting::before_the_deadline;
use crate::common::fifo::make_fifo;
use crate::common::process::{end, signal_group};
use crate::common::program::write_program;

/// A login shell that says it has started and then never answers, as one does whose
/// startup files hang.
pub(crate) struct HungLoginShell {
    files: tempfile::TempDir,
    started: Cell<Option<u32>>,
    /// The reading end of a pipe the shell holds open for as long as it runs.
    held_open: RefCell<Option<File>>,
}

impl HungLoginShell {
    pub(crate) fn install() -> Self {
        let files = tempfile::tempdir().unwrap();
        for fifo in ["started", "held-open", "never"] {
            make_fifo(&files.path().join(fifo));
        }
        let shell = Self {
            files,
            started: Cell::new(None),
            held_open: RefCell::new(None),
        };
        let script = format!(
            "#!/bin/sh\necho $$ > '{}'\nexec 3> '{}'\nread line < '{}'\n",
            shell.file("started").display(),
            shell.file("held-open").display(),
            shell.file("never").display()
        );
        write_program(&shell.path(), &script);

        shell
    }

    pub(crate) fn path(&self) -> PathBuf {
        self.file("shell")
    }

    fn file(&self, name: &str) -> PathBuf {
        self.files.path().join(name)
    }

    pub(crate) fn wait_until_started(&self) {
        let pid = std::fs::read_to_string(self.file("started")).unwrap();
        self.started.set(Some(pid.trim().parse().unwrap()));
        let held_open = File::open(self.file("held-open")).unwrap();
        self.held_open.replace(Some(held_open));
    }

    /// Wait until the shell that started has ended, which closes its end of the pipe.
    pub(crate) fn wait_until_gone(&self) {
        let mut held_open = self.held_open.take().expect("the shell has started");
        before_the_deadline("the login shell ends", move || {
            held_open.read_to_end(&mut Vec::new())
        })
        .unwrap();
    }
}

impl Drop for HungLoginShell {
    fn drop(&mut self) {
        if let Some(pid) = self.started.get() {
            signal_group(pid, libc::SIGKILL);
            end(pid, libc::SIGKILL);
        }
    }
}
