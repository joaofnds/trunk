use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::process::{Child, ExitStatus, Stdio};
use std::sync::mpsc::channel;

use super::harness::ServeHarness;
use super::listening::Listening;
use super::server::Server;
use super::tailscale_stand_in::TailscaleStandIn;
use super::web_socket::SECRET;
use crate::common::waiting::DEADLINE;

pub(crate) const THE_OWNERS_ACCOUNT: &str = "ada";

pub(super) fn as_dscl_prints(accounts: &[&str]) -> String {
    let records: Vec<String> = accounts
        .iter()
        .zip(501..)
        .map(|(name, uid)| {
            format!(
                "<dict><key>dsAttrTypeStandard:AuthenticationAuthority</key><array><string>;ShadowHash;</string></array><key>dsAttrTypeStandard:RecordName</key><array><string>{name}</string></array><key>dsAttrTypeStandard:UniqueID</key><array><string>{uid}</string></array></dict>"
            )
        })
        .collect();

    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><array>{}</array></plist>\n",
        records.concat()
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Deadlines {
    ByTheClock,
    Told,
}

impl ServeHarness {
    pub(crate) fn listen(&self) -> Listening {
        self.listen_with(Deadlines::ByTheClock)
    }

    pub(crate) fn listen_with(&self, deadlines: Deadlines) -> Listening {
        let (child, client) = self.start_listener(deadlines, &[THE_OWNERS_ACCOUNT]);
        self.listening(child, client)
    }

    /// Start `trunk serve --port 0` on a Mac where each of `accounts` is one a
    /// person signs in to, and wait for it to exit having never listened. A
    /// listener that listens instead is killed at once, so the test fails on what
    /// it said rather than hanging until nextest kills the test and leaves the
    /// listener, in a process group of its own, running.
    pub(crate) fn listener_exit(&self, accounts: &[&str]) -> (ExitStatus, String) {
        let (mut child, _client) = self.start_listener(Deadlines::ByTheClock, accounts);
        let output = child.stdout.take().expect("the listener's output is piped");
        let mut server = Server::watch(child, self.directories());
        let mut said = String::new();
        for line in BufReader::new(output).lines() {
            let line = line.unwrap();
            said.push_str(&line);
            said.push('\n');
            if line.starts_with("listening on") {
                server.kill();
                break;
            }
        }

        (server.exit(), said)
    }

    pub(crate) fn last_exit(&self) -> Option<String> {
        let line = std::fs::read_to_string(self.store().join("sharing-last-exit")).ok()?;
        let (_at, reason) = line.trim_end().split_once(' ')?;

        Some(reason.to_owned())
    }

    pub(crate) fn refusals(&self) -> Vec<String> {
        let log =
            std::fs::read_to_string(self.store().join("sharing-refusals")).unwrap_or_default();

        log.lines()
            .filter_map(|line| line.split_once(' '))
            .map(|(_at, reason)| reason.to_owned())
            .collect()
    }

    fn start_listener(&self, deadlines: Deadlines, accounts: &[&str]) -> (Child, TailscaleStandIn) {
        let client = TailscaleStandIn::install(self.home());
        self.accounts_are(accounts);

        let mut command = self.trunk_command();
        command
            .args(["serve", "--port", "0"])
            .env("TRUNK_TAILSCALE", client.program())
            .env("TRUNK_ACCOUNTS", self.accounts())
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        if deadlines == Deadlines::Told {
            command.env("TRUNK_SERVE_DEADLINES", "input");
        }
        if let Some(count) = self.sessions_at_once {
            command.env("TRUNK_SERVE_SESSIONS", count.to_string());
        }
        if self.secret {
            std::fs::write(self.store().join("sharing-secret"), SECRET).unwrap();
        }

        (command.spawn().expect("start trunk serve --port 0"), client)
    }

    fn listening(&self, mut child: Child, client: TailscaleStandIn) -> Listening {
        let output = child.stdout.take().expect("the listener's output is piped");
        let deadlines = child.stdin.take().expect("the listener's input is piped");
        let (said, lines) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines() {
                let Ok(line) = line else { return };

                if said.send(line).is_err() {
                    return;
                }
            }
        });
        let first = lines
            .recv_timeout(DEADLINE)
            .expect("the listener says where it listens");
        let address = first
            .strip_prefix("listening on ")
            .unwrap_or_else(|| panic!("the listener said {first:?}"))
            .to_owned();

        Listening {
            server: Server::watch(child, self.directories()),
            tailscale: client,
            address,
            lines,
            said: Vec::new(),
            deadlines,
        }
    }
}
