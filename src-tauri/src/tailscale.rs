mod status;

pub(crate) use status::{Mac, Status, short_name};
use std::future::Future;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

const TIME_TO_ANSWER: Duration = Duration::from_secs(5);

const INSTALLED_AT: [&str; 3] = [
    "/Applications/Tailscale.app/Contents/MacOS/tailscale",
    "/usr/local/bin/tailscale",
    "/opt/homebrew/bin/tailscale",
];

#[derive(Debug, Clone)]
pub(crate) struct Tailscale {
    program: PathBuf,
}

impl Tailscale {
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

    #[expect(clippy::disallowed_methods, reason = "this is the real wait")]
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

#[must_use]
pub(crate) fn may_pass(failure: &io::Error) -> bool {
    let Some(inner) = failure.get_ref() else {
        return false;
    };

    inner.is::<Passing>()
}

#[derive(Debug)]
struct Passing(&'static str);

impl std::fmt::Display for Passing {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.0)
    }
}

impl std::error::Error for Passing {}

fn unasked(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::NotConnected, why)
}

#[cfg(test)]
mod tests;
