use std::path::PathBuf;
use std::process::{ExitStatus, Stdio};
use std::time::Duration;

use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::time::{Instant, timeout_at};
use trunk_git::error::{Code, TrunkError};

use crate::fetch_worker::{
    ASKING_ARGUMENT, ASKS_TO_WRITE, FetchOutcome, MAY_WRITE, RESOLVED_PATH_VARIABLE,
    WORKER_ARGUMENT, WorkerRequest, WorkerResult,
};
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
    ///
    /// Stopping the worker while it moves a branch would leave the branch locked, and every
    /// later fetch refused. So a cancellation no longer reaches it once it may write, and
    /// the writes get a `deadline` of their own.
    pub(super) async fn run(
        &self,
        request: &WorkerRequest,
        reservation: &RemoteReservation<'_>,
        deadline: Duration,
    ) -> Result<FetchOutcome, TrunkError> {
        refuse_cancelled(reservation)?;
        let request = serde_json::to_string(request).map_err(|_| {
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

        let answered = converse(&mut child, &request, reservation, deadline).await;
        if answered.is_err() {
            process.stop();
            let _ = child.wait().await;
        }
        reservation.exited();
        refuse_cancelled(reservation)?;

        let (status, answer) = answered?;
        read_answer(status, &answer)
    }

    fn spawn(&self) -> Result<Child, TrunkError> {
        let executable = self.executable.as_ref().ok_or_else(|| {
            TrunkError::new(Code::WorkerUnavailable, "Fetch worker is unavailable")
        })?;
        let mut command = Command::from(trunk_git::child::command(executable));
        command
            .args([WORKER_ARGUMENT, ASKING_ARGUMENT])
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

/// Hand the worker its request, let it write once it asks to, then wait for its exit and
/// for the end of its output, which a process it started can hold open after it.
async fn converse(
    child: &mut Child,
    request: &str,
    reservation: &RemoteReservation<'_>,
    deadline: Duration,
) -> Result<(ExitStatus, String), TrunkError> {
    let mut input = child
        .stdin
        .take()
        .ok_or_else(|| TrunkError::new(Code::WorkerProtocol, "Fetch worker input unavailable"))?;
    let output = child
        .stdout
        .take()
        .ok_or_else(|| TrunkError::new(Code::WorkerProtocol, "Fetch worker output unavailable"))?;
    let mut output = BufReader::new(output.take(LONGEST_ANSWER));

    let mut by = Instant::now() + deadline;
    within(by, tell(&mut input, request)).await?;
    let mut answer = within(by, next_line(&mut output)).await?;
    if answer.trim_end() == ASKS_TO_WRITE {
        reservation.let_finish()?;
        by = Instant::now() + deadline;
        within(by, tell(&mut input, MAY_WRITE)).await?;
        answer = within(by, next_line(&mut output)).await?;
    }
    drop(input);

    let status = within(by, ended(child, &mut output)).await?;
    Ok((status, answer))
}

async fn within<T>(
    by: Instant,
    step: impl Future<Output = Result<T, TrunkError>>,
) -> Result<T, TrunkError> {
    timeout_at(by, step)
        .await
        .map_err(|_| TrunkError::new(Code::TimedOut, "Automatic fetch exceeded its deadline"))?
}

async fn tell(input: &mut ChildStdin, line: &str) -> Result<(), TrunkError> {
    input
        .write_all(format!("{line}\n").as_bytes())
        .await
        .map_err(|error| {
            TrunkError::new(
                Code::WorkerInput,
                format!("Fetch worker input could not be written: {error}"),
            )
        })
}

async fn next_line(output: &mut (impl AsyncBufRead + Unpin)) -> Result<String, TrunkError> {
    let mut line = String::new();
    output.read_line(&mut line).await.map_err(unread)?;

    Ok(line)
}

async fn ended(
    child: &mut Child,
    output: &mut (impl AsyncBufRead + Unpin),
) -> Result<ExitStatus, TrunkError> {
    let mut rest = Vec::new();
    let (status, _) = tokio::try_join!(
        async {
            child.wait().await.map_err(|error| {
                TrunkError::new(
                    Code::WorkerWait,
                    format!("Fetch worker exit could not be observed: {error}"),
                )
            })
        },
        async { output.read_to_end(&mut rest).await.map_err(unread) }
    )?;

    Ok(status)
}

fn unread(error: std::io::Error) -> TrunkError {
    TrunkError::new(
        Code::WorkerOutput,
        format!("Fetch worker output could not be read: {error}"),
    )
}

fn read_answer(status: ExitStatus, answer: &str) -> Result<FetchOutcome, TrunkError> {
    if !status.success() {
        return Err(TrunkError::new(
            Code::WorkerFailed,
            "Fetch worker did not exit normally",
        ));
    }

    let answer: WorkerResult = serde_json::from_str(answer).map_err(|_| {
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
