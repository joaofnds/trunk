//! The Mac sharing runs on: its Tailscale client, its accounts, launchd, and the
//! socket table. Each read here only reads; each change is one the Sharing section
//! asked for.

use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::process::Output;
use std::time::Duration;

use trunk_git::error::TrunkError;

use super::agent::TIME_TO_STOP;
use super::system::{Listener, System};
use crate::serve::SERVE_PORT;
use crate::serve::accounts::{Directory, SignIns};
use crate::tailscale::{Status, Tailscale};
use launchd::Launchd;
use listener_port::ListenerPort;
use program::{ran, said, succeeded, unanswered};
use serve_mapping::mapped_to;

mod host_name;
mod launchd;
mod listener_port;
mod program;
mod serve_mapping;

/// How long each program asked here is given to answer. Each answers from the
/// daemon beside it in well under a second, so one that takes longer is stuck.
const TIME_TO_ANSWER: Duration = Duration::from_secs(5);

const NOT_INSTALLED: &str = "Tailscale is not installed on this Mac";

/// This Mac, as the account running Trunk sees it.
pub(crate) struct Mac {
    tailscale: Option<Tailscale>,
    directory: Directory,
    /// This Mac's launchd, which a test host leaves alone: it has no job there and
    /// starts none.
    launchd: Option<Launchd>,
    /// The port the listener answers on, which a test host leaves alone: nothing
    /// listens on it there.
    listener_port: Option<ListenerPort>,
    /// The deadline of each call but the one that stops the listener.
    answer_by: CallDeadline,
    /// The deadline of the call that stops the listener, which launchd answers once
    /// the listener has ended its sessions or been killed.
    stop_by: CallDeadline,
}

/// Makes the deadline of one call when the call starts.
type CallDeadline = fn() -> Pin<Box<dyn Future<Output = ()> + Send>>;

impl Mac {
    /// The Mac `variable` describes: its Tailscale client, and in a build for tests
    /// the accounts a test names in place of dscl's and, with `TRUNK_LAUNCHD` set to
    /// `absent`, a launchd and a listener's port it leaves alone.
    #[must_use]
    #[expect(
        clippy::disallowed_methods,
        reason = "the waits it holds are the real ones"
    )]
    pub(crate) fn from_environment(variable: impl Fn(&str) -> Option<String>) -> Self {
        let on_a_test_host = on_a_test_host(&variable);

        Self {
            tailscale: Tailscale::from_environment(&variable, Path::is_file),
            directory: Directory::from_environment(&variable),
            launchd: (!on_a_test_host).then(Launchd::of_this_account),
            listener_port: (!on_a_test_host).then(ListenerPort::trunks),
            answer_by: || Box::pin(tokio::time::sleep(TIME_TO_ANSWER)),
            stop_by: || Box::pin(tokio::time::sleep(TIME_TO_STOP)),
        }
    }

    async fn tailscale_answered(&self, arguments: &[&str]) -> Result<Output, TrunkError> {
        let Some(tailscale) = &self.tailscale else {
            return Err(unanswered(NOT_INSTALLED));
        };

        ran(tailscale.command(arguments), (self.answer_by)()).await
    }
}

#[cfg(feature = "test-util")]
fn on_a_test_host(variable: impl Fn(&str) -> Option<String>) -> bool {
    variable("TRUNK_LAUNCHD").as_deref() == Some("absent")
}

#[cfg(not(feature = "test-util"))]
fn on_a_test_host(_: impl Fn(&str) -> Option<String>) -> bool {
    false
}

impl System for Mac {
    async fn tailscale(&self) -> Result<Status, TrunkError> {
        let Some(tailscale) = &self.tailscale else {
            return Err(unanswered(NOT_INSTALLED));
        };

        tailscale
            .status_before((self.answer_by)())
            .await
            .map_err(|error| unanswered(error.to_string()))
    }

    async fn sign_ins(&self) -> Result<SignIns, TrunkError> {
        self.directory
            .signs_in((self.answer_by)())
            .await
            .map_err(|error| unanswered(error.to_string()))
    }

    async fn mapping(&self) -> Result<Option<String>, TrunkError> {
        let printed = self
            .tailscale_answered(&["serve", "status", "--json"])
            .await?;
        if !printed.status.success() {
            return Err(unanswered(format!(
                "Tailscale could not say what Serve maps: {}",
                said(&printed)
            )));
        }

        mapped_to(&printed.stdout)
    }

    async fn map(&self, target: &str) -> Result<(), TrunkError> {
        let https = format!("--https={SERVE_PORT}");
        // With HTTPS off for the tailnet the client prints where to turn it on and
        // exits 0, so whether it mapped is read back by the caller as well.
        let printed = self
            .tailscale_answered(&["serve", "--bg", &https, target])
            .await?;

        succeeded(&printed)
    }

    async fn unmap(&self) -> Result<(), TrunkError> {
        let https = format!("--https={SERVE_PORT}");
        // With no path named, `off` removes every handler on the port, a user's
        // own beside Trunk's.
        let printed = self
            .tailscale_answered(&["serve", &https, "--set-path=/", "off"])
            .await?;

        succeeded(&printed)
    }

    async fn loaded(&self) -> Result<bool, TrunkError> {
        let Some(launchd) = &self.launchd else {
            return Ok(false);
        };

        launchd.loaded((self.answer_by)()).await
    }

    async fn disabled(&self) -> Result<bool, TrunkError> {
        let Some(launchd) = &self.launchd else {
            return Ok(false);
        };

        launchd.disabled((self.answer_by)()).await
    }

    async fn bootstrap(&self, plist: &Path) -> Result<(), TrunkError> {
        let Some(launchd) = &self.launchd else {
            return Err(unanswered("this test host's launchd starts no job"));
        };

        launchd.bootstrap(plist, (self.answer_by)()).await
    }

    async fn bootout(&self) -> Result<(), TrunkError> {
        let Some(launchd) = &self.launchd else {
            return Ok(());
        };

        launchd.bootout((self.stop_by)()).await
    }

    async fn listener(&self) -> Result<Listener, TrunkError> {
        let Some(port) = &self.listener_port else {
            return Ok(Listener::Nobody);
        };

        port.listener((self.answer_by)()).await
    }

    async fn port_answers(&self) -> bool {
        let Some(port) = &self.listener_port else {
            return false;
        };

        port.answers((self.answer_by)()).await
    }

    fn host_name(&self) -> Option<String> {
        host_name::host_name()
    }
}

#[cfg(test)]
mod tests;
