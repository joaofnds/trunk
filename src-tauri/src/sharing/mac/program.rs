use std::future::Future;
use std::path::Path;
use std::process::{Output, Stdio};

use trunk_git::error::{Code, TrunkError};

pub(super) async fn answered(
    program: &Path,
    arguments: &[&str],
    expired: impl Future<Output = ()>,
) -> Result<Output, TrunkError> {
    let mut command = tokio::process::Command::from(trunk_git::child::command(program));
    command
        .args(arguments)
        .stdin(Stdio::null())
        .kill_on_drop(true);

    ran(command, expired).await
}

pub(super) async fn ran(
    mut command: tokio::process::Command,
    expired: impl Future<Output = ()>,
) -> Result<Output, TrunkError> {
    let name = Path::new(command.as_std().get_program())
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let running = command.output();

    tokio::select! {
        biased;
        () = expired => Err(unanswered(format!("{name} did not answer in time"))),
        output = running => output.map_err(|error| unanswered(format!("{name} could not be run: {error}"))),
    }
}

pub(super) fn succeeded(printed: &Output) -> Result<(), TrunkError> {
    if printed.status.success() {
        return Ok(());
    }

    Err(unanswered(said(printed)))
}

pub(super) fn said(printed: &Output) -> String {
    let said = String::from_utf8_lossy(&printed.stderr).trim().to_owned();
    if said.is_empty() {
        return printed.status.to_string();
    }

    said
}

pub(super) fn unanswered(why: impl Into<String>) -> TrunkError {
    TrunkError::new(Code::SharingUnanswered, why)
}
