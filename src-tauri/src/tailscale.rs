//! What the Tailscale client on this machine says of the machine and its tailnet
//! (`docs/decisions/2026-12-03-machines-reach-each-other-through-tailscale-serve.md`).

mod status;

pub(crate) use status::{Mac, Status, short_name};
use std::future::Future;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

/// How long the client is given to say how this machine stands. It answers from the
/// daemon beside it, so one that takes longer is stuck.
const TIME_TO_ANSWER: Duration = Duration::from_secs(5);

/// Where the Tailscale client is installed, in the order it is looked for: inside
/// the app Tailscale's Standalone and App Store builds install, then where its
/// command line is linked on the path.
const INSTALLED_AT: [&str; 3] = [
    "/Applications/Tailscale.app/Contents/MacOS/tailscale",
    "/usr/local/bin/tailscale",
    "/opt/homebrew/bin/tailscale",
];

/// The Tailscale client on this machine.
#[derive(Debug, Clone)]
pub(crate) struct Tailscale {
    program: PathBuf,
}

impl Tailscale {
    /// The client the variable `TRUNK_TAILSCALE` names in `variable`, or else the
    /// first place it is installed at that `installed` says holds it. `None` when
    /// neither finds one.
    pub(crate) fn from_environment(
        variable: impl Fn(&str) -> Option<String>,
        installed: impl Fn(&Path) -> bool,
    ) -> Option<Self> {
        let named = variable("TRUNK_TAILSCALE")
            .filter(|program| !program.is_empty())
            .map(PathBuf::from);
        let program = named.or_else(|| {
            INSTALLED_AT
                .iter()
                .map(PathBuf::from)
                .find(|place| installed(place))
        })?;

        Some(Self { program })
    }

    /// How this machine stands on its tailnet, read from `tailscale status --json`.
    ///
    /// # Errors
    ///
    /// Returns why in words a user is shown: the client could not be run, did not
    /// answer in time or failed, or Tailscale is not connected on this machine.
    pub(crate) async fn status(&self) -> io::Result<Status> {
        self.status_before(tokio::time::sleep(TIME_TO_ANSWER)).await
    }

    /// A run of the client with `arguments`, its input closed. The client inside
    /// Tailscale's app opens the app instead when nothing says it was started from a
    /// shell, as for an app opened from the Finder or a job launchd starts, so it is
    /// told to answer as its command line.
    #[must_use]
    pub(crate) fn command(&self, arguments: &[&str]) -> tokio::process::Command {
        let mut command = tokio::process::Command::from(trunk_git::child::command(&self.program));
        command
            .args(arguments)
            .env("TAILSCALE_BE_CLI", "1")
            .stdin(Stdio::null())
            .kill_on_drop(true);

        command
    }

    /// How this machine stands on its tailnet, as `status` reads it, unless
    /// `expired` completes first.
    ///
    /// # Errors
    ///
    /// As `status`.
    pub(crate) async fn status_before(
        &self,
        expired: impl Future<Output = ()>,
    ) -> io::Result<Status> {
        let asked = self.command(&["status", "--json"]).output();
        let output = tokio::select! {
            biased;
            () = expired => return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                Passing("Tailscale on this machine did not answer in time"),
            )),
            output = asked => output,
        }
        .map_err(|error| {
            unasked(&format!(
                "Tailscale could not be run on this machine: {error}"
            ))
        })?;
        if !output.status.success() {
            let said = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            let why = if said.is_empty() {
                output.status.to_string()
            } else {
                said
            };
            return Err(unasked(&format!("Tailscale on this machine failed: {why}")));
        }

        Status::read(&output.stdout)
    }
}

/// Whether `failure`, from `status`, may pass with no change made anywhere.
///
/// It may when the client did not answer in time or Tailscale is still starting.
/// Any other failure stays until something changes on this machine or in
/// Tailscale.
#[must_use]
pub(crate) fn may_pass(failure: &io::Error) -> bool {
    let Some(inner) = failure.get_ref() else {
        return false;
    };

    inner.is::<Passing>()
}

/// A failure to learn this machine's status, in words a user is shown, that may
/// pass by itself.
#[derive(Debug)]
struct Passing(&'static str);

impl std::fmt::Display for Passing {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.0)
    }
}

impl std::error::Error for Passing {}

/// A failure to learn this machine's status, in words a user is shown.
fn unasked(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::NotConnected, why)
}

#[cfg(test)]
mod tests;
