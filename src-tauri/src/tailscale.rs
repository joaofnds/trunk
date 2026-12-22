//! What the Tailscale client on this machine says of the machine and its tailnet
//! (`docs/decisions/2026-12-03-machines-reach-each-other-through-tailscale-serve.md`).

use std::collections::HashMap;
use std::future::Future;
use std::io;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use ts_rs::TS;

use serde::Deserialize;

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
pub struct Tailscale {
    program: PathBuf,
}

/// This machine as its Tailscale client sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    /// The login this machine is signed in to the tailnet with. `None` for a tagged
    /// machine, which belongs to no login.
    pub login: Option<String>,
    /// This machine's name on the tailnet, `delta.tail1234.ts.net`, with no final dot.
    pub name: String,
    /// What a machine's short name is followed by to make its name on the tailnet,
    /// `tail1234.ts.net`.
    pub suffix: String,
    /// Each machine on the tailnet by its short name in lowercase, this one among
    /// them, and whether it is signed in with this machine's login.
    pub machines: HashMap<String, bool>,
    /// This machine's own addresses on the tailnet.
    pub addresses: Vec<IpAddr>,
    /// Whether the tailnet names its machines through `MagicDNS`, which Serve's
    /// certificates need.
    pub magic_dns: bool,
    /// Whether the tailnet lets this machine have HTTPS certificates.
    pub https: bool,
    /// The other Macs signed in with this machine's login, the machines that can share
    /// with it, by short name. None for a tagged machine, which has no login.
    pub macs: Vec<Mac>,
}

/// A Mac signed in with this machine's login, as the tailnet last saw it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, TS)]
pub struct Mac {
    /// Its short name, the one a tab and the dial use.
    pub name: String,
    /// Whether the tailnet holds it connected now.
    pub online: bool,
    /// When the tailnet last saw it connected, as Tailscale writes the time, for a Mac
    /// that is offline.
    pub last_seen: Option<String>,
}

impl Status {
    /// Whether the machine with the short name `machine` is signed in with this
    /// machine's login, or `None` when the tailnet has no machine by that name. No
    /// machine is a tagged machine's own, since it has no login.
    #[must_use]
    pub fn is_own(&self, machine: &str) -> Option<bool> {
        self.machines.get(&machine.to_ascii_lowercase()).copied()
    }
}

impl Tailscale {
    /// The client the variable `TRUNK_TAILSCALE` names in `variable`, or else the
    /// first place it is installed at that `installed` says holds it. `None` when
    /// neither finds one.
    pub fn from_environment(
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
    pub async fn status(&self) -> io::Result<Status> {
        self.status_before(tokio::time::sleep(TIME_TO_ANSWER)).await
    }

    /// A run of the client with `arguments`, its input closed. The client inside
    /// Tailscale's app opens the app instead when nothing says it was started from a
    /// shell, as for an app opened from the Finder or a job launchd starts, so it is
    /// told to answer as its command line.
    #[must_use]
    pub fn command(&self, arguments: &[&str]) -> tokio::process::Command {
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
    pub async fn status_before(&self, expired: impl Future<Output = ()>) -> io::Result<Status> {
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

impl Status {
    /// The status the client printed as `json`.
    ///
    /// # Errors
    ///
    /// Returns why when it is not the client's status, or says Tailscale is not
    /// connected.
    #[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
    pub fn read(json: &[u8]) -> io::Result<Self> {
        let printed: Printed = serde_json::from_slice(json).map_err(|_| {
            unasked("Tailscale on this machine said something Trunk does not understand")
        })?;
        let ("Running", Some(own), Some(tailnet)) = (
            printed.backend_state.as_str(),
            printed.this_machine,
            printed.tailnet,
        ) else {
            if STARTING.contains(&printed.backend_state.as_str()) {
                return Err(io::Error::new(
                    io::ErrorKind::NotConnected,
                    Passing("Tailscale on this machine is still starting"),
                ));
            }
            return Err(unasked("Tailscale is not connected on this machine"));
        };

        let login = if own.tags.is_empty() {
            printed
                .users
                .get(&own.user_id.to_string())
                .map(|user| user.login_name.clone())
        } else {
            None
        };
        let is_own = |machine: &Machine| {
            login.is_some() && machine.tags.is_empty() && machine.user_id == own.user_id
        };
        let machines = printed
            .peers
            .values()
            .chain([&own])
            .map(|machine| (machine.short_name(), is_own(machine)))
            .collect();
        let mut macs: Vec<Mac> = printed
            .peers
            .values()
            .filter(|machine| is_own(machine) && machine.os == MAC_OS)
            .map(|machine| Mac {
                name: machine.short_name(),
                online: machine.online,
                last_seen: machine.last_seen.clone().filter(|_| !machine.online),
            })
            .collect();
        macs.sort_by(|one, other| one.name.cmp(&other.name));

        Ok(Self {
            name: own.dns_name.trim_end_matches('.').to_owned(),
            suffix: tailnet.magic_dns_suffix.trim_end_matches('.').to_owned(),
            login,
            machines,
            magic_dns: tailnet.magic_dns_enabled,
            https: own.capabilities.contains_key(HTTPS),
            addresses: own.addresses,
            macs,
        })
    }
}

/// What Tailscale's status names a Mac's operating system, the only one sharing runs on.
const MAC_OS: &str = "macOS";

/// The states Tailscale passes through on its way to `Running` with no one
/// acting, as `ipn.State` names them in `ipn/backend.go`.
const STARTING: [&str; 2] = ["NoState", "Starting"];

/// The capability a tailnet gives a machine that may have HTTPS certificates, which
/// `tailscale serve` checks for itself (`enableFeatureInteractive` in
/// `cmd/tailscale/cli/serve_legacy.go`).
const HTTPS: &str = "https";

/// Whether `failure`, from `status`, may pass with no change made anywhere.
///
/// It may when the client did not answer in time or Tailscale is still starting.
/// Any other failure stays until something changes on this machine or in
/// Tailscale.
#[must_use]
pub fn may_pass(failure: &io::Error) -> bool {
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

/// What this side reads of `tailscale status --json`.
#[derive(Deserialize)]
struct Printed {
    #[serde(rename = "BackendState")]
    backend_state: String,
    /// This machine, which a client signed out of the tailnet may leave out.
    #[serde(rename = "Self", default)]
    this_machine: Option<Machine>,
    /// Every other machine on the tailnet, by its node key.
    #[serde(rename = "Peer", default)]
    peers: HashMap<String, Machine>,
    /// Each login on the tailnet, by its id written as text.
    #[serde(rename = "User", default)]
    users: HashMap<String, User>,
    /// The tailnet, `null` while the client is signed out.
    #[serde(rename = "CurrentTailnet", default)]
    tailnet: Option<Tailnet>,
}

#[derive(Deserialize)]
struct Machine {
    #[serde(rename = "UserID")]
    user_id: u64,
    #[serde(rename = "DNSName")]
    dns_name: String,
    #[serde(rename = "Tags", default)]
    tags: Vec<String>,
    #[serde(rename = "TailscaleIPs", default)]
    addresses: Vec<IpAddr>,
    #[serde(rename = "CapMap", default)]
    capabilities: HashMap<String, serde_json::Value>,
    #[serde(rename = "OS", default)]
    os: String,
    #[serde(rename = "Online", default)]
    online: bool,
    #[serde(rename = "LastSeen", default)]
    last_seen: Option<String>,
}

impl Machine {
    fn short_name(&self) -> String {
        short_name(&self.dns_name)
    }
}

/// The first label of the machine named `dns_name` on the tailnet, in lowercase,
/// the name the tailnet's machines go by.
#[must_use]
pub fn short_name(dns_name: &str) -> String {
    dns_name
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

#[derive(Deserialize)]
struct User {
    #[serde(rename = "LoginName")]
    login_name: String,
}

#[derive(Deserialize)]
struct Tailnet {
    #[serde(rename = "MagicDNSSuffix")]
    magic_dns_suffix: String,
    #[serde(rename = "MagicDNSEnabled", default)]
    magic_dns_enabled: bool,
}

#[cfg(test)]
mod tests;
