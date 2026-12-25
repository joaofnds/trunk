use std::path::PathBuf;
use std::process::{ExitStatus, Stdio};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::{Child, Command};
use trunk_git::error::{Code, TrunkError};

use crate::fetch_worker::{FetchOutcome, RESOLVED_PATH_VARIABLE, WorkerRequest, WorkerResult};
use crate::remote_ops::{RemoteProcess, RemoteReservation};

const LONGEST_ANSWER: u64 = 65_536;

/// Fetches in a process of its own, so a deadline can end the DNS lookups and credential
/// helpers it waits on.
pub(super) struct FetchWorker {
    executable: Option<PathBuf>,
}

impl FetchWorker {
    pub(super) const fn new(executable: Option<PathBuf>) -> Self {
        Self { executable }
    }

    /// Run one request to its end. The worker has exited when this returns, whatever it
    /// returns, so the caller may release the reservation.
    pub(super) async fn run(
        &self,
        request: &WorkerRequest,
        reservation: &RemoteReservation<'_>,
        deadline: Duration,
    ) -> Result<FetchOutcome, TrunkError> {
        refuse_cancelled(reservation)?;
        let request = serde_json::to_vec(request).map_err(|_| {
            TrunkError::new(Code::WorkerProtocol, "Fetch request could not be encoded")
        })?;
        let mut child = self.spawn()?;
        let process = RemoteProcess::background(child.id().ok_or_else(|| {
            TrunkError::new(
                Code::WorkerUnavailable,
                "Fetch worker has no process identity",
            )
        })?);
        reservation.attach(process);

        let answered = tokio::time::timeout(deadline, converse(&mut child, &request)).await;
        if !matches!(answered, Ok(Ok(_))) {
            process.stop();
            let _ = child.wait().await;
        }
        reservation.exited();
        refuse_cancelled(reservation)?;

        let (status, answer) = answered.map_err(|_| {
            TrunkError::new(Code::TimedOut, "Automatic fetch exceeded its deadline")
        })??;
        read_answer(status, &answer)
    }

    fn spawn(&self) -> Result<Child, TrunkError> {
        let executable = self.executable.as_ref().ok_or_else(|| {
            TrunkError::new(Code::WorkerUnavailable, "Fetch worker is unavailable")
        })?;
        let mut command = Command::from(trunk_git::child::command(executable));
        command
            .arg("--background-fetch-worker")
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        if let Some(path) = crate::shell_env::resolved_path() {
            command.env(RESOLVED_PATH_VARIABLE, path);
        }
        #[cfg(unix)]
        trunk_git::child::lead_own_session(command.as_std_mut());

        command.spawn().map_err(|error| {
            TrunkError::new(
                Code::WorkerUnavailable,
                format!("Fetch worker could not start: {error}"),
            )
        })
    }
}

fn refuse_cancelled(reservation: &RemoteReservation<'_>) -> Result<(), TrunkError> {
    if reservation.cancelled() {
        return Err(TrunkError::new(
            Code::Cancelled,
            "Automatic fetch cancelled",
        ));
    }

    Ok(())
}

/// Hand the worker its request, then wait for its exit and for the end of its output,
/// which a process it started can hold open after it.
async fn converse(child: &mut Child, request: &[u8]) -> Result<(ExitStatus, Vec<u8>), TrunkError> {
    let mut input = child
        .stdin
        .take()
        .ok_or_else(|| TrunkError::new(Code::WorkerProtocol, "Fetch worker input unavailable"))?;
    let output = child
        .stdout
        .take()
        .ok_or_else(|| TrunkError::new(Code::WorkerProtocol, "Fetch worker output unavailable"))?;

    input.write_all(request).await.map_err(|error| {
        TrunkError::new(
            Code::WorkerInput,
            format!("Fetch worker input could not be written: {error}"),
        )
    })?;
    drop(input);

    let mut answer = Vec::new();
    let mut limited = output.take(LONGEST_ANSWER);
    let (status, _) = tokio::try_join!(
        async {
            child.wait().await.map_err(|error| {
                TrunkError::new(
                    Code::WorkerWait,
                    format!("Fetch worker exit could not be observed: {error}"),
                )
            })
        },
        async {
            limited.read_to_end(&mut answer).await.map_err(|error| {
                TrunkError::new(
                    Code::WorkerOutput,
                    format!("Fetch worker output could not be read: {error}"),
                )
            })
        }
    )?;

    Ok((status, answer))
}

fn read_answer(status: ExitStatus, answer: &[u8]) -> Result<FetchOutcome, TrunkError> {
    if !status.success() {
        return Err(TrunkError::new(
            Code::WorkerFailed,
            "Fetch worker did not exit normally",
        ));
    }

    let answer: WorkerResult = serde_json::from_slice(answer).map_err(|_| {
        TrunkError::new(
            Code::WorkerProtocol,
            "Fetch worker returned an invalid result",
        )
    })?;

    Ok(FetchOutcome {
        result: answer.error.map_or(Ok(()), Err),
        metadata_written: answer.metadata_written,
    })
}

#[cfg(test)]
mod tests;
