use std::io::{self, ErrorKind};
use std::process::Output;
use std::time::Duration;

use trunk_git::child::ProcessGroup;
use trunk_git::error::{Code, TrunkError};
use trunk_git::remote_failure;

use super::{RunningGit, UserGit, refusal};
use crate::remote_ops::{self, RemoteReservation};

/// Whoever cancels `reservation` stops this git.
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

    pub(crate) async fn finish(self) -> Result<Output, TrunkError> {
        let ended = self.running.wait().await;

        answer(self.reservation, ended)
    }

    pub(crate) async fn finish_within(self, deadline: Duration) -> Result<(), TrunkError> {
        let ended = self.running.wait_bounded(deadline).await;

        answer(self.reservation, ended).map(drop)
    }
}

fn answer(
    reservation: &RemoteReservation<'_>,
    ended: io::Result<Output>,
) -> Result<Output, TrunkError> {
    reservation.exited();
    let ended = match ended {
        Ok(output) if output.status.success() => return Ok(output),
        ended => ended,
    };

    if reservation.cancelled() {
        return Err(remote_ops::operation_cancelled());
    }

    let output = ended.map_err(unfinished)?;
    let mut refused = remote_failure::classify(&String::from_utf8_lossy(&output.stderr));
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

/// Fetch and push report on stderr, and the merge a pull runs names its conflicts on
/// stdout.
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
