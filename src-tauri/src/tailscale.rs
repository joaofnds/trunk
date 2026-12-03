//! What the Tailscale client on this machine says of the machine and its tailnet
//! (`docs/decisions/2026-12-03-machines-reach-each-other-through-tailscale-serve.md`).

use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use serde::Deserialize;

/// How long the client is given to say how this machine stands. It answers from the
/// daemon beside it, so one that takes longer is stuck.
const TIME_TO_ANSWER: Duration = Duration::from_secs(5);

/// The Tailscale client, as the program `TRUNK_TAILSCALE` names.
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
}

impl Tailscale {
    /// The client the variable `TRUNK_TAILSCALE` names in `variable`, or `None` when
    /// it names none.
    pub fn from_environment(variable: impl Fn(&str) -> Option<String>) -> Option<Self> {
        let program = variable("TRUNK_TAILSCALE").filter(|program| !program.is_empty())?;

        Some(Self {
            program: program.into(),
        })
    }

    /// How this machine stands on its tailnet, read from `tailscale status --json`.
    ///
    /// # Errors
    ///
    /// Returns why in words a user is shown: the client could not be run, did not
    /// answer in time or failed, or Tailscale is not connected on this machine.
    pub async fn status(&self) -> io::Result<Status> {
        let asked = tokio::process::Command::new(&self.program)
            .args(["status", "--json"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .output();
        let output = tokio::time::timeout(TIME_TO_ANSWER, asked)
            .await
            .map_err(|_| unasked("Tailscale on this machine did not answer in time"))?
            .map_err(|error| {
                unasked(&format!(
                    "Tailscale could not be run on this machine: {error}"
                ))
            })?;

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
    pub fn read(json: &[u8]) -> io::Result<Self> {
        let printed: Printed = serde_json::from_slice(json).map_err(|_| {
            unasked("Tailscale on this machine said something Trunk does not understand")
        })?;
        if printed.backend_state != "Running" {
            return Err(unasked("Tailscale is not connected on this machine"));
        }

        let own = &printed.this_machine;
        let login = own
            .tags
            .is_empty()
            .then(|| printed.users.get(&own.user_id.to_string()))
            .flatten()
            .map(|user| user.login_name.clone());

        Ok(Self {
            login,
            name: own.dns_name.trim_end_matches('.').to_owned(),
            suffix: printed
                .tailnet
                .magic_dns_suffix
                .trim_end_matches('.')
                .to_owned(),
        })
    }
}

/// A failure to learn this machine's status, in words a user is shown.
fn unasked(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::NotConnected, why)
}

/// What this side reads of `tailscale status --json`.
#[derive(Deserialize)]
struct Printed {
    #[serde(rename = "BackendState")]
    backend_state: String,
    #[serde(rename = "Self")]
    this_machine: Machine,
    /// Each login on the tailnet, by its id written as text.
    #[serde(rename = "User", default)]
    users: HashMap<String, User>,
    #[serde(rename = "CurrentTailnet")]
    tailnet: Tailnet,
}

#[derive(Deserialize)]
struct Machine {
    #[serde(rename = "UserID")]
    user_id: u64,
    #[serde(rename = "DNSName")]
    dns_name: String,
    #[serde(rename = "Tags", default)]
    tags: Vec<String>,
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn status(own: &serde_json::Value) -> serde_json::Value {
        json!({
            "BackendState": "Running",
            "Self": own,
            "User": {
                "7": { "LoginName": "ada@example.com" },
                "9": { "LoginName": "tagged-devices" },
            },
            "CurrentTailnet": { "MagicDNSSuffix": "tail1234.ts.net" },
        })
    }

    fn read(printed: &serde_json::Value) -> io::Result<Status> {
        Status::read(&serde_json::to_vec(printed).unwrap())
    }

    #[test]
    fn a_machine_is_known_by_its_login_and_its_name_on_the_tailnet() {
        let printed = status(&json!({ "UserID": 7, "DNSName": "delta.tail1234.ts.net." }));

        assert_eq!(
            read(&printed).unwrap(),
            Status {
                login: Some("ada@example.com".into()),
                name: "delta.tail1234.ts.net".into(),
                suffix: "tail1234.ts.net".into(),
            }
        );
    }

    #[test]
    fn a_tagged_machine_has_no_login() {
        let printed = status(&json!({
            "UserID": 9,
            "DNSName": "ci.tail1234.ts.net.",
            "Tags": ["tag:ci"],
        }));

        assert_eq!(read(&printed).unwrap().login, None);
    }

    #[test]
    fn a_machine_whose_tailscale_is_not_connected_has_no_status() {
        let mut printed = status(&json!({ "UserID": 7, "DNSName": "delta.tail1234.ts.net." }));
        printed["BackendState"] = json!("Stopped");

        let failure = read(&printed).unwrap_err();

        assert_eq!(
            failure.to_string(),
            "Tailscale is not connected on this machine"
        );
    }

    #[test]
    fn a_client_named_by_nothing_is_no_client() {
        let empty = Tailscale::from_environment(|_| Some(String::new()));

        assert!(empty.is_none());
    }
}
