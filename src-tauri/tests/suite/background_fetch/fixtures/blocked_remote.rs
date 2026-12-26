use serde_json::Value;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::thread::{self, JoinHandle};
use trunk_lib::repo_changed::RepoChanged;

use crate::common::fifo::make_fifo;
use crate::common::program::write_program;

/// The program git starts to reach a remote, which answers nothing until it is released.
pub(crate) struct BlockedRemote {
    directory: tempfile::TempDir,
    wake: File,
    reader: Option<JoinHandle<()>>,
    exit: PathBuf,
    exit_reader: Option<JoinHandle<()>>,
}

impl BlockedRemote {
    pub(crate) fn setup(events: Sender<FetchEvent>) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let ready = directory.path().join("ready");
        let blocked = directory.path().join("blocked");
        let exit = directory.path().join("lifetime");
        make_fifo(&ready);
        make_fifo(&blocked);
        make_fifo(&exit);
        write_program(
            &directory.path().join("upload-pack"),
            &format!(
                "#!/bin/sh\nexec 3> {}\nprintf 'ready\\n' > {}\nIFS= read -r marker < {}\nexec git-upload-pack \"$@\"\n",
                shell_quote(&exit),
                shell_quote(&ready),
                shell_quote(&blocked),
            ),
        );
        let wake = open_both_ends(&ready);

        Self {
            directory,
            reader: Some(report_blocked(&wake, events.clone())),
            wake,
            exit_reader: Some(report_exit(exit.clone(), events)),
            exit,
        }
    }

    /// The command line for a remote's `uploadpack` setting.
    pub(crate) fn upload_pack(&self) -> String {
        shell_quote(&self.directory.path().join("upload-pack"))
    }

    pub(crate) fn release(&self) {
        let mut blocked = OpenOptions::new()
            .write(true)
            .open(self.directory.path().join("blocked"))
            .unwrap();
        blocked.write_all(b"go\n").unwrap();
    }

    pub(crate) fn wait_until_reached(events: &Receiver<FetchEvent>) {
        match events.recv().unwrap() {
            FetchEvent::RemoteReached => {}
            FetchEvent::RemoteExited => {
                panic!("the remote exited before it was blocked")
            }
            FetchEvent::WorktreeChanged(_) => {
                panic!("a local edit was reported before the remote was blocked")
            }
            FetchEvent::Finished(report) => {
                panic!("the fetch finished before it reached the remote: {report}")
            }
        }
    }

    pub(crate) fn wait_for_exit(events: &Receiver<FetchEvent>) {
        loop {
            match events.recv().unwrap() {
                FetchEvent::RemoteExited => break,
                FetchEvent::Finished(_) | FetchEvent::WorktreeChanged(_) => {}
                FetchEvent::RemoteReached => panic!("the remote was reached twice"),
            }
        }
    }
}

impl Drop for BlockedRemote {
    fn drop(&mut self) {
        let _ = self.wake.write_all(b"closed\n");
        self.reader.take().unwrap().join().unwrap();
        // Also unblock the lifetime reader if git never started the program. Opening
        // both ends never waits for a second FIFO opener.
        drop(open_both_ends(&self.exit));
        self.exit_reader.take().unwrap().join().unwrap();
    }
}

pub(crate) enum FetchEvent {
    RemoteReached,
    RemoteExited,
    WorktreeChanged(RepoChanged),
    Finished(Value),
}

fn report_blocked(ready: &File, events: Sender<FetchEvent>) -> JoinHandle<()> {
    let mut ready = BufReader::new(ready.try_clone().unwrap());
    thread::spawn(move || {
        let mut line = String::new();
        ready.read_line(&mut line).unwrap();
        if line == "ready\n" {
            let _ = events.send(FetchEvent::RemoteReached);
        }
    })
}

fn report_exit(exit: PathBuf, events: Sender<FetchEvent>) -> JoinHandle<()> {
    thread::spawn(move || {
        let mut lifetime = File::open(exit).unwrap();
        let mut byte = [0_u8; 1];
        assert_eq!(lifetime.read(&mut byte).unwrap(), 0);
        let _ = events.send(FetchEvent::RemoteExited);
    })
}

fn open_both_ends(fifo: &Path) -> File {
    OpenOptions::new()
        .read(true)
        .write(true)
        .open(fifo)
        .unwrap()
}

fn shell_quote(path: &Path) -> String {
    format!("'{}'", path.to_str().unwrap().replace('\'', "'\\''"))
}
