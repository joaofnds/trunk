use std::process::{Child, Command, ExitStatus};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use super::waiting::DEADLINE;
use crate::common::process::{end, signal_group};

/// A running `trunk serve` process, in a process group of its own, so that what it
/// started can be told from everything else on the machine.
pub(crate) struct Server {
    pid: u32,
    exits: Receiver<ExitStatus>,
    exited: Option<ExitStatus>,
    /// Its home and its store, which a server still running would create again
    /// were they removed under it.
    _directories: Directories,
}

pub(super) type Directories = (Arc<tempfile::TempDir>, Option<Arc<tempfile::TempDir>>);

impl Server {
    pub(super) fn watch(mut child: Child, directories: Directories) -> Self {
        let pid = child.id();
        let (exited, exits) = channel();
        std::thread::spawn(move || exited.send(child.wait().expect("wait for the server")));

        Self {
            pid,
            exits,
            exited: None,
            _directories: directories,
        }
    }

    pub(crate) fn terminate(&self) {
        end(self.pid, libc::SIGTERM);
    }

    /// Whether the process started is the parent of the running process `child`,
    /// as `ps` says.
    pub(crate) fn is_parent_of(&self, child: u32) -> bool {
        let printed = Command::new("ps")
            .args(["-o", "ppid=", "-p", &child.to_string()])
            .output()
            .expect("run ps");
        assert!(printed.status.success(), "ps knows no process {child}");

        String::from_utf8_lossy(&printed.stdout).trim() == self.pid.to_string()
    }

    /// Wait for the process to exit.
    pub(crate) fn exit(&mut self) -> ExitStatus {
        let status = self
            .exits
            .recv_timeout(DEADLINE)
            .expect("the server did not exit");
        self.exited = Some(status);
        status
    }

    /// Whether a process the server started is still running. Ask once the server
    /// has exited.
    pub(crate) fn left_a_process_running(&self) -> bool {
        signal_group(self.pid, 0)
    }

    /// Kill it and what it started at once.
    pub(super) fn kill(&self) {
        signal_group(self.pid, libc::SIGKILL);
    }

    fn exits_when_told_to_terminate(&self) -> bool {
        self.terminate();
        self.exits.recv_timeout(DEADLINE).is_ok()
    }
}

impl Drop for Server {
    /// A server killed while it is exiting leaves its coverage profile cut short,
    /// and one such profile fails the whole coverage run. So a server still running
    /// is told to terminate and left to exit before what it started is killed.
    fn drop(&mut self) {
        let hung = self.exited.is_none()
            && !std::thread::panicking()
            && !self.exits_when_told_to_terminate();
        self.kill();

        assert!(
            !hung,
            "the server was told to terminate as its test ended and did not exit"
        );
    }
}
