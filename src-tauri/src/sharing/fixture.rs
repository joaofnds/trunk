mod home;
mod kinds;
mod system;
mod timing;

use std::collections::HashMap;

use trunk_git::error::TrunkError;

use super::agent::TARGET;
use super::system::Listener;
use crate::activity::{Activity, ActivityState};
use crate::tailscale::Status;

pub(super) use home::{home, secret};
pub(super) use kinds::{blocked_by, mapped_to, stopped, unavailable};
pub(super) use system::Fake;
pub(super) use timing::{at_once, hurried, hurried_to_listen, patient};

/// It names no file, because turning sharing off removes files, and a mistake there would
/// remove the Trunk installed on the machine that runs the tests.
pub(super) const PROGRAM: &str = "/nonexistent/Applications/Trunk.app/Contents/MacOS/trunk";
pub(super) const HOST_NAME: &str = "ada-studio";

pub(super) fn activity() -> Activity {
    ActivityState::default().acquire().unwrap()
}

#[derive(Clone)]
pub(super) struct Mac {
    pub(super) tailscale: Result<Status, TrunkError>,
    pub(super) host_name: Option<&'static str>,
    pub(super) accounts: Vec<&'static str>,
    pub(super) directories: Vec<&'static str>,
    pub(super) mapping: Option<String>,
    pub(super) loaded: bool,
    pub(super) disabled: bool,
    pub(super) listener: Listener,
    pub(super) another_account_listens: bool,
    pub(super) starts: bool,
    pub(super) stops: bool,
    pub(super) maps: bool,
    pub(super) looks_to_answer: usize,
    pub(super) looks_to_end: usize,
    pub(super) exits_with: Option<&'static str>,
    pub(super) failing: &'static [&'static str],
    pub(super) listening_when_mapped: Option<Listener>,
}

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

pub(super) fn mapped() -> String {
    format!("{TARGET}/an-earlier-secret-0123456789abcdef")
}
