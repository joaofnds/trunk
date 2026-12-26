use std::io::{self, ErrorKind};
use std::process::Output;
use std::time::Duration;

use trunk_git::child::ProcessGroup;
use trunk_git::error::{Code, TrunkError};

use super::git_error::classify_git_error;
use super::{RunningGit, UserGit, refusal};
use crate::remote_ops::{self, RemoteReservation};

/// Git at work on a remote, which whoever cancels `reservation` stops.
pub(crate) struct ReservedGit<'a> {
    running: RunningGit,
    reservation: &'a RemoteReservation<'a>,
}

impl<'a> ReservedGit<'a> {
    pub(crate) fn start(
        git: UserGit,
        reservation: &'a RemoteReservation<'a>,
    ) -> Result<Self, TrunkError> {
        let running = git.spawn().map_err(unfinished)?;
        if let Some(pid) = running.id() {
            reservation.attach(ProcessGroup { pid });
        }

        Ok(Self {
            running,
            reservation,
        })
    }

    pub(crate) async fn finish(self) -> Result<(), TrunkError> {
        let ended = self.running.wait().await;

        answer(self.reservation, ended)
    }

    pub(crate) async fn finish_within(self, deadline: Duration) -> Result<(), TrunkError> {
        let ended = self.running.wait_bounded(deadline).await;

        answer(self.reservation, ended)
    }
}

fn answer(
    reservation: &RemoteReservation<'_>,
    ended: io::Result<Output>,
) -> Result<(), TrunkError> {
    reservation.exited();
    if ended.as_ref().is_ok_and(|output| output.status.success()) {
        return Ok(());
    }

    if reservation.cancelled() {
        return Err(remote_ops::operation_cancelled());
    }

    let output = ended.map_err(unfinished)?;
    let mut refused = classify_git_error(&String::from_utf8_lossy(&output.stderr));
    refused.message = what_git_said(&output);
    Err(refused)
}

fn unfinished(error: io::Error) -> TrunkError {
    let code = match error.kind() {
        ErrorKind::TimedOut => Code::TimedOut,
        _ => Code::RemoteError,
    };

    TrunkError::new(code, error.to_string())
}

/// Everything git said about a remote command that failed: its stderr, where fetch
/// and push report, then its stdout, where the merge a pull runs names its conflicts.
fn what_git_said(output: &Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let said: Vec<&str> = [stderr.trim(), stdout.trim()]
        .into_iter()
        .filter(|text| !text.is_empty())
        .collect();
    if said.is_empty() {
        return refusal(output);
    }

    said.join("\n")
}

#[cfg(all(test, unix))]
mod tests;
