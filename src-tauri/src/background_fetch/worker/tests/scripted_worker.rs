use std::ffi::CString;
use std::fs::{File, Permissions};
use std::io::{BufRead, BufReader, Read};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use tempfile::TempDir;
use tokio::sync::oneshot::{Receiver, channel, error::RecvError};
use trunk_git::error::TrunkError;

use crate::background_fetch::worker::FetchWorker;
use crate::fetch_worker::{FetchOutcome, WorkerRequest};
use crate::remote_ops::{RemoteOps, RemoteReservation, RemoteTarget};
use crate::repo_path::fixture::REPO;

const DEADLINE: Duration = Duration::from_secs(60);

pub(super) struct ScriptedWorker {
    directory: TempDir,
}

/// What a process says over its pipe. `rest` arrives once every process holding the pipe
/// open has exited.
pub(super) struct Report {
    pub(super) pid: Receiver<i32>,
    pub(super) rest: Receiver<String>,
}

impl ScriptedWorker {
    pub(super) fn new() -> Self {
        let worker = Self {
            directory: tempfile::tempdir().unwrap(),
        };
        worker.pipe("blocked");

        worker
    }

    pub(super) fn reports(&self, name: &str) -> Report {
        self.pipe(name);
        let path = self.directory.path().join(name);
        let (pid_sender, pid) = channel();
        let (rest_sender, rest) = channel();
        std::thread::spawn(move || {
            let mut pipe = BufReader::new(File::open(path).unwrap());
            let mut line = String::new();
            pipe.read_line(&mut line).unwrap();
            let _ = pid_sender.send(line.trim().parse().unwrap());

            let mut remaining = String::new();
            pipe.read_to_string(&mut remaining).unwrap();
            let _ = rest_sender.send(remaining);
        });

        Report { pid, rest }
    }

    pub(super) fn runs(&self, script: &str) {
        let path = self.script();
        let directory = self.directory.path().display();
        std::fs::write(&path, format!("#!/bin/sh\ncd '{directory}'\n{script}\n")).unwrap();
        std::fs::set_permissions(&path, Permissions::from_mode(0o700)).unwrap();
    }

    pub(super) async fn outlasts_its_deadline(
        &self,
        started: impl Future<Output = Result<i32, RecvError>>,
    ) -> (TrunkError, i32) {
        let running = Mutex::new(RemoteOps::default());
        let reservation = reserved(&running);
        let request = request();
        let worker = FetchWorker::new(Some(self.script()));

        let (answer, pid) = tokio::join!(worker.run(&request, &reservation, DEADLINE), async {
            let pid = started.await.unwrap();
            tokio::time::pause();
            tokio::time::advance(DEADLINE).await;
            tokio::time::resume();
            pid
        });

        (answer.err().unwrap(), pid)
    }

    pub(super) async fn takes_most_of_a_deadline_at_each(
        &self,
        steps: [Receiver<i32>; 2],
    ) -> Result<FetchOutcome, TrunkError> {
        let running = Mutex::new(RemoteOps::default());
        let reservation = reserved(&running);
        let request = request();
        let worker = FetchWorker::new(Some(self.script()));

        let (outcome, ()) = tokio::join!(worker.run(&request, &reservation, DEADLINE), async {
            for step in steps {
                step.await.unwrap();
                tokio::time::pause();
                tokio::time::advance(DEADLINE * 2 / 3).await;
                tokio::time::resume();
                self.unblock().await;
            }
        });

        outcome
    }

    pub(super) async fn is_cancelled_before_it_asks(&self, started: Receiver<i32>) -> TrunkError {
        let running = Mutex::new(RemoteOps::default());
        let reservation = reserved(&running);
        let request = request();
        let worker = FetchWorker::new(Some(self.script()));

        let (answer, ()) = tokio::join!(worker.run(&request, &reservation, DEADLINE), async {
            started.await.unwrap();
            running.lock().unwrap().cancel(&REPO);
            self.unblock().await;
        });

        answer.err().unwrap()
    }

    async fn unblock(&self) {
        let path = self.directory.path().join("blocked");
        tokio::task::spawn_blocking(move || std::fs::write(path, "go\n").unwrap())
            .await
            .unwrap();
    }

    pub(super) async fn cannot_start(&self) -> TrunkError {
        let running = Mutex::new(RemoteOps::default());
        let reservation = reserved(&running);
        let worker = FetchWorker::new(Some(self.script()));

        let answer = worker.run(&request(), &reservation, DEADLINE).await;

        answer.err().unwrap()
    }

    fn script(&self) -> std::path::PathBuf {
        self.directory.path().join("script")
    }

    fn pipe(&self, name: &str) {
        let path = self.directory.path().join(name);
        let path = CString::new(path.as_os_str().as_bytes()).unwrap();
        // SAFETY: the CString lives through the call.
        assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
    }
}

fn reserved(running: &Mutex<RemoteOps>) -> RemoteReservation<'_> {
    RemoteReservation::acquire_background_checked(
        running,
        RemoteTarget {
            path: &REPO,
            common: Path::new("common"),
        },
        || true,
    )
    .unwrap()
}

fn request() -> WorkerRequest {
    WorkerRequest {
        path: "repo".into(),
        remote: "origin".into(),
        append_fetch_head: false,
    }
}

/// An exited process keeps its PID until its parent waits for it, so only `ECHILD` shows
/// that the parent did.
pub(super) fn assert_reaped(pid: i32) {
    // SAFETY: a null status pointer is permitted.
    let waited = unsafe { libc::waitpid(pid, std::ptr::null_mut(), libc::WNOHANG) };
    let error = std::io::Error::last_os_error().raw_os_error();
    assert_eq!((waited, error), (-1, Some(libc::ECHILD)));
}
