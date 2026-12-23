use serde_json::Value;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::thread::{self, JoinHandle};
use trunk_lib::watcher::RepoChanged;

pub struct BlockedWorker {
    directory: tempfile::TempDir,
    pub executable: PathBuf,
    wake: File,
    reader: Option<JoinHandle<()>>,
    exit: PathBuf,
    exit_reader: Option<JoinHandle<()>>,
}

impl BlockedWorker {
    pub fn setup(events: Sender<FetchEvent>) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let ready = directory.path().join("ready");
        let blocked = directory.path().join("blocked");
        let exit = directory.path().join("helper-lifetime");
        create_fifo(&ready);
        create_fifo(&blocked);
        create_fifo(&exit);
        let descendant = directory.path().join("blocked-descendant.sh");
        std::fs::write(
            &descendant,
            format!(
                "exec 3> {}\nprintf 'ready\\n' > {}\nIFS= read -r marker < {}\n",
                shell_quote(&exit),
                shell_quote(&ready),
                shell_quote(&blocked),
            ),
        )
        .unwrap();
        let executable = directory.path().join("fetch-worker");
        write_program(&executable, &worker_blocked_by(&descendant));
        let wake = open_both_ends(&ready);

        Self {
            directory,
            executable,
            reader: Some(report_blocked(&wake, events.clone())),
            wake,
            exit_reader: Some(report_exit(exit.clone(), events)),
            exit,
        }
    }

    pub fn shell_setup(events: Sender<FetchEvent>) -> Self {
        let worker = Self::setup(events);
        let shell = worker.directory.path().join("blocked-descendant.sh");
        let script = std::fs::read_to_string(&shell).unwrap();
        write_program(&shell, &format!("#!/bin/sh\n{script}"));
        write_program(
            &worker.executable,
            &format!(
                "#!/bin/sh\nexport SHELL={}\nexec {} --background-fetch-worker\n",
                shell_quote(&shell),
                shell_quote(Path::new(env!("CARGO_BIN_EXE_trunk"))),
            ),
        );

        worker
    }

    /// Let the blocked remote's fetch end, as a remote that answers at last.
    pub fn release(&self) {
        let mut blocked = OpenOptions::new()
            .write(true)
            .open(self.directory.path().join("blocked"))
            .unwrap();
        blocked.write_all(b"go\n").unwrap();
    }

    pub fn wait_for_request(events: &Receiver<FetchEvent>) {
        match events.recv().unwrap() {
            FetchEvent::WorkerBlocked => {}
            FetchEvent::DescendantExited => {
                panic!("the descendant exited before reaching its request barrier")
            }
            FetchEvent::WorktreeChanged(_) => {
                panic!("a local edit was reported before the descendant request barrier")
            }
            FetchEvent::Finished(report) => {
                panic!("the fetch finished before reaching the worker barrier: {report}")
            }
        }
    }

    pub fn wait_for_exit(events: &Receiver<FetchEvent>) {
        loop {
            match events.recv().unwrap() {
                FetchEvent::DescendantExited => break,
                FetchEvent::Finished(_) | FetchEvent::WorktreeChanged(_) => {}
                FetchEvent::WorkerBlocked => {
                    panic!("the descendant request barrier was reported twice")
                }
            }
        }
    }
}

impl Drop for BlockedWorker {
    fn drop(&mut self) {
        let _ = self.wake.write_all(b"closed\n");
        self.reader.take().unwrap().join().unwrap();
        // Also unblock the lifetime reader if a transport failure never launched
        // the descendant. Opening both ends never waits for a second FIFO opener.
        drop(open_both_ends(&self.exit));
        self.exit_reader.take().unwrap().join().unwrap();
    }
}

pub enum FetchEvent {
    WorkerBlocked,
    DescendantExited,
    WorktreeChanged(RepoChanged),
    Finished(Value),
}

fn worker_blocked_by(descendant: &Path) -> String {
    format!(
        "#!/bin/sh\nIFS= read -r request || [ -n \"$request\" ]\ncase \"$request\" in\n  *'\"remote\":\"blocked\"'*) /bin/sh {} & descendant=$!; wait \"$descendant\" ;;\n  *) printf '%s' \"$request\" | {} --background-fetch-worker ;;\nesac\n",
        shell_quote(descendant),
        shell_quote(Path::new(env!("CARGO_BIN_EXE_trunk"))),
    )
}

fn report_blocked(ready: &File, events: Sender<FetchEvent>) -> JoinHandle<()> {
    let mut ready = BufReader::new(ready.try_clone().unwrap());
    thread::spawn(move || {
        let mut line = String::new();
        ready.read_line(&mut line).unwrap();
        if line == "ready\n" {
            let _ = events.send(FetchEvent::WorkerBlocked);
        }
    })
}

fn report_exit(exit: PathBuf, events: Sender<FetchEvent>) -> JoinHandle<()> {
    thread::spawn(move || {
        let mut lifetime = File::open(exit).unwrap();
        let mut byte = [0_u8; 1];
        assert_eq!(lifetime.read(&mut byte).unwrap(), 0);
        let _ = events.send(FetchEvent::DescendantExited);
    })
}

fn write_program(path: &Path, script: &str) {
    std::fs::write(path, script).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)).unwrap();
}

fn open_both_ends(fifo: &Path) -> File {
    OpenOptions::new()
        .read(true)
        .write(true)
        .open(fifo)
        .unwrap()
}

fn create_fifo(path: &Path) {
    let path = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
    // SAFETY: the path is a valid NUL-terminated string in an owned temporary directory.
    assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
}

fn shell_quote(path: &Path) -> String {
    format!("'{}'", path.to_str().unwrap().replace('\'', "'\\''"))
}
