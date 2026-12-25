use super::{Passing, unasked};
use serde::Deserialize;
use std::collections::HashMap;
use std::io;
use std::net::IpAddr;
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Status {
    /// The login this machine is signed in to the tailnet with. `None` for a tagged
    /// machine, which belongs to no login.
    pub login: Option<String>,
    /// This machine's name on the tailnet, `delta.tail1234.ts.net`, with no final dot.
    pub name: String,
    pub suffix: String,
    /// Each machine on the tailnet by its short name in lowercase, this one among
    /// them, and whether it is signed in with this machine's login.
    pub machines: HashMap<String, bool>,
    pub addresses: Vec<IpAddr>,
    pub magic_dns: bool,
    pub https: bool,
    pub macs: Vec<Mac>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, TS)]
pub(crate) struct Mac {
    pub name: String,
    pub online: bool,
    pub last_seen: Option<String>,
}

impl Status {
    pub(crate) fn read(json: &[u8]) -> io::Result<Self> {
        let printed: Printed = serde_json::from_slice(json).map_err(|_| {
            unasked("Tailscale on this machine said something Trunk does not understand")
        })?;
        let ("Running", Some(own), Some(tailnet)) = (
            printed.backend_state.as_str(),
            printed.this_machine,
            printed.tailnet,
        ) else {
            return Err(not_running(&printed.backend_state));
        };

        let owner = Owner::of(&own, &printed.users);
        let machines = printed
            .peers
            .values()
            .chain([&own])
            .map(|machine| (machine.short_name(), owner.has(machine)))
            .collect();

        Ok(Self {
            name: own.dns_name.trim_end_matches('.').to_owned(),
            suffix: tailnet.magic_dns_suffix.trim_end_matches('.').to_owned(),
            macs: owner.macs(printed.peers.values()),
            login: owner.login,
            machines,
            magic_dns: tailnet.magic_dns_enabled,
            https: own.capabilities.contains_key(HTTPS),
            addresses: own.addresses,
        })
    }

    /// Whether the machine with the short name `machine` is signed in with this
    /// machine's login, or `None` when the tailnet has no machine by that name. No
    /// machine is a tagged machine's own, since it has no login.
    #[must_use]
    pub(crate) fn is_own(&self, machine: &str) -> Option<bool> {
        self.machines.get(&machine.to_ascii_lowercase()).copied()
    }
}

fn not_running(state: &str) -> io::Error {
    if STARTING.contains(&state) {
        return io::Error::new(
            io::ErrorKind::NotConnected,
            Passing("Tailscale on this machine is still starting"),
        );
    }

    unasked("Tailscale is not connected on this machine")
}

struct Owner {
    user_id: u64,
    /// `None` for a tagged machine, which has no login.
    login: Option<String>,
}

impl Owner {
    fn of(machine: &Machine, users: &HashMap<String, User>) -> Self {
        let login = users
            .get(&machine.user_id.to_string())
            .filter(|_| machine.tags.is_empty())
            .map(|user| user.login_name.clone());

        Self {
            user_id: machine.user_id,
            login,
        }
    }

    const fn has(&self, machine: &Machine) -> bool {
        self.login.is_some() && machine.tags.is_empty() && machine.user_id == self.user_id
    }

    fn macs<'a>(&self, machines: impl Iterator<Item = &'a Machine>) -> Vec<Mac> {
        let mut macs: Vec<Mac> = machines
            .filter(|machine| self.has(machine) && machine.os == MAC_OS)
            .map(|machine| Mac {
                name: machine.short_name(),
                online: machine.online,
                last_seen: machine.last_seen.clone().filter(|_| !machine.online),
            })
            .collect();
        macs.sort_by(|one, other| one.name.cmp(&other.name));

        macs
    }
}

const MAC_OS: &str = "macOS";

/// The states Tailscale passes through on its way to `Running` with no one
/// acting, as `ipn.State` names them in `ipn/backend.go`.
const STARTING: [&str; 2] = ["NoState", "Starting"];

/// The capability a tailnet gives a machine that may have HTTPS certificates, which
/// `tailscale serve` checks for itself (`enableFeatureInteractive` in
/// `cmd/tailscale/cli/serve_legacy.go`).
const HTTPS: &str = "https";

#[must_use]
pub(crate) fn short_name(dns_name: &str) -> String {
    dns_name
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

#[derive(Deserialize)]
struct Printed {
    #[serde(rename = "BackendState")]
    backend_state: String,
    /// This machine, which a client signed out of the tailnet may leave out.
    #[serde(rename = "Self", default)]
    this_machine: Option<Machine>,
    #[serde(rename = "Peer", default)]
    peers: HashMap<String, Machine>,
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
