//! A Mac as a test sets it up, and a home whose sharing files are its own.

mod home;
mod system;
mod timing;

use std::collections::HashMap;

use trunk_git::error::TrunkError;

use super::agent::TARGET;
use super::system::Listener;
use crate::tailscale::Status;

pub(super) use home::{home, secret};
pub(super) use system::Fake;
pub(super) use timing::{at_once, hurried, hurried_to_listen, patient};

pub(super) const PROGRAM: &str = "/Applications/Trunk.app/Contents/MacOS/trunk";
/// This Mac's name on its local network, as the fake tells it.
pub(super) const HOST_NAME: &str = "ada-studio";

/// A Mac as the fake shows it, and what its launchd and Serve do when asked.
#[derive(Clone)]
pub(super) struct Mac {
    pub(super) tailscale: Result<Status, TrunkError>,
    /// Its name on its local network, when the kernel gives one.
    pub(super) host_name: Option<&'static str>,
    pub(super) accounts: Vec<&'static str>,
    /// The node of each directory server it also signs accounts in from.
    pub(super) directories: Vec<&'static str>,
    pub(super) mapping: Option<String>,
    pub(super) loaded: bool,
    pub(super) disabled: bool,
    pub(super) listener: Listener,
    /// Whether a process of another account, which no look at the listener
    /// sees, accepts connections on its port.
    pub(super) another_account_listens: bool,
    /// Whether loading the job starts the listener.
    pub(super) starts: bool,
    /// Whether unloading the job stops it.
    pub(super) stops: bool,
    /// Whether `tailscale serve` maps the port when asked.
    pub(super) maps: bool,
    /// How many looks at the listener, once the job is loaded, find it not yet
    /// answering.
    pub(super) looks_to_answer: usize,
    /// How many looks at the job, once it is unloaded, find it still loaded
    /// while its process ends its sessions.
    pub(super) looks_to_end: usize,
    /// The last exit the listener writes as its process ends.
    pub(super) exits_with: Option<&'static str>,
    /// The calls that fail.
    pub(super) failing: &'static [&'static str],
    /// Who listened on the listener's port when Serve mapped the sharing port.
    pub(super) listening_when_mapped: Option<Listener>,
}

/// A machine signed in to a tailnet that names machines and certifies them.
pub(super) fn connected() -> Status {
    Status {
        login: Some("ada@example.com".into()),
        name: "delta.tail1234.ts.net".into(),
        suffix: "tail1234.ts.net".into(),
        machines: HashMap::new(),
        addresses: Vec::new(),
        magic_dns: true,
        https: true,
        macs: Vec::new(),
    }
}

pub(super) fn sharable() -> Mac {
    Mac {
        tailscale: Ok(connected()),
        host_name: Some(HOST_NAME),
        accounts: vec!["ada"],
        directories: Vec::new(),
        mapping: None,
        loaded: false,
        disabled: false,
        listener: Listener::Nobody,
        another_account_listens: false,
        starts: true,
        stops: true,
        maps: true,
        looks_to_answer: 0,
        looks_to_end: 0,
        exits_with: None,
        failing: &[],
        listening_when_mapped: None,
    }
}

pub(super) fn on() -> Mac {
    Mac {
        mapping: Some(mapped()),
        loaded: true,
        listener: Listener::Program(PROGRAM.into()),
        ..sharable()
    }
}

/// What Serve maps the sharing port to once an earlier Turn On mapped it.
pub(super) fn mapped() -> String {
    format!("{TARGET}/an-earlier-secret-0123456789abcdef")
}
