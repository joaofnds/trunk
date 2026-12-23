use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::thread::{self, JoinHandle};
use trunk_lib::watcher::RepoChanged;

pub struct BlockedWorker {
    pub directory: tempfile::TempDir,
    pub executable: PathBuf,
    pub wake: std::fs::File,
    pub reader: Option<JoinHandle<()>>,
    pub exit: PathBuf,
    pub exit_reader: Option<JoinHandle<()>>,
}

impl BlockedWorker {
    #[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
    pub fn setup(events: Sender<FetchEvent>) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let ready = dir.path().join("ready");
        let blocked = dir.path().join("blocked");
        let exit = dir.path().join("helper-lifetime");
        create_fifo(&ready);
        create_fifo(&blocked);
        create_fifo(&exit);
        let ready_file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&ready)
            .unwrap();
        let descendant_script = dir.path().join("blocked-descendant.sh");
        std::fs::write(
            &descendant_script,
            format!(
                "exec 3> {}\nprintf 'ready\\n' > {}\nIFS= read -r marker < {}\n",
                shell_quote(&exit),
                shell_quote(&ready),
                shell_quote(&blocked),
            ),
        )
        .unwrap();
        let executable = dir.path().join("fetch-worker");
        std::fs::write(
            &executable,
            format!(
                "#!/bin/sh\nIFS= read -r request || [ -n \"$request\" ]\ncase \"$request\" in\n  *'\"remote\":\"blocked\"'*) /bin/sh {} & descendant=$!; wait \"$descendant\" ;;\n  *) printf '%s' \"$request\" | {} --background-fetch-worker ;;\nesac\n",
                shell_quote(&descendant_script),
                shell_quote(Path::new(env!("CARGO_BIN_EXE_trunk"))),
            ),
        )
        .unwrap();
        std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o700)).unwrap();
        let exit_path = exit.clone();
        let exit_events = events.clone();
        let exit_reader = thread::spawn(move || {
            let mut lifetime = std::fs::File::open(exit_path).unwrap();
            let mut byte = [0_u8; 1];
            assert_eq!(lifetime.read(&mut byte).unwrap(), 0);
            let _ = exit_events.send(FetchEvent::DescendantExited);
        });
        let mut ready = BufReader::new(ready_file.try_clone().unwrap());
        let reader = thread::spawn(move || {
            let mut line = String::new();
            ready.read_line(&mut line).unwrap();
            if line == "ready\n" {
                let _ = events.send(FetchEvent::WorkerBlocked);
            }
        });
        Self {
            directory: dir,
            executable,
            wake: ready_file,
            reader: Some(reader),
            exit,
            exit_reader: Some(exit_reader),
        }
    }

    pub fn shell_setup(events: Sender<FetchEvent>) -> Self {
        let worker = Self::setup(events);
        let shell = worker.directory.path().join("blocked-descendant.sh");
        let script = std::fs::read_to_string(&shell).unwrap();
        std::fs::write(&shell, format!("#!/bin/sh\n{script}")).unwrap();
        std::fs::set_permissions(&shell, std::fs::Permissions::from_mode(0o700)).unwrap();
        std::fs::write(
            &worker.executable,
            format!(
                "#!/bin/sh\nexport SHELL={}\nexec {} --background-fetch-worker\n",
                shell_quote(&shell),
                shell_quote(Path::new(env!("CARGO_BIN_EXE_trunk"))),
            ),
        )
        .unwrap();

        worker
    }

    /// Let the blocked remote's fetch end, as a remote that answers at last.
    pub fn release(&self) {
        let mut blocked = std::fs::OpenOptions::new()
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
        drop(
            std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&self.exit)
                .unwrap(),
        );
        self.exit_reader.take().unwrap().join().unwrap();
    }
}

pub enum FetchEvent {
    WorkerBlocked,
    DescendantExited,
    WorktreeChanged(RepoChanged),
    Finished(Value),
}

pub fn create_fifo(path: &Path) {
    let path = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
    // SAFETY: the path is a valid NUL-terminated string in an owned temporary directory.
    assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
}

pub fn shell_quote(path: &Path) -> String {
    format!("'{}'", path.to_str().unwrap().replace('\'', "'\\''"))
}
