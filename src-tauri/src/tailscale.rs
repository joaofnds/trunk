//! What the Tailscale client on this machine says of the machine and its tailnet
//! (`docs/decisions/2026-12-03-machines-reach-each-other-through-tailscale-serve.md`).

use std::collections::HashMap;
use std::future::Future;
use std::io;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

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
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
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
    fn a_machine_is_known_by_its_login_its_name_and_its_addresses_on_the_tailnet() {
        let printed = status(&json!({
            "UserID": 7,
            "DNSName": "delta.tail1234.ts.net.",
            "TailscaleIPs": ["100.111.161.6", "fd7a:115c:a1e0::f135:a107"],
        }));

        assert_eq!(
            read(&printed).unwrap(),
            Status {
                login: Some("ada@example.com".into()),
                name: "delta.tail1234.ts.net".into(),
                suffix: "tail1234.ts.net".into(),
                machines: HashMap::from([("delta".to_owned(), true)]),
                addresses: vec![
                    "100.111.161.6".parse().unwrap(),
                    "fd7a:115c:a1e0::f135:a107".parse().unwrap()
                ],
                magic_dns: false,
                https: false,
                macs: Vec::new(),
            }
        );
    }

    #[test]
    fn a_tailnet_says_whether_it_names_machines_and_gives_this_one_certificates() {
        let mut printed = status(&json!({
            "UserID": 7,
            "DNSName": "delta.tail1234.ts.net.",
            "CapMap": { "https": null, "funnel": null },
        }));
        printed["CurrentTailnet"]["MagicDNSEnabled"] = json!(true);

        let read = read(&printed).unwrap();

        assert!(read.magic_dns && read.https);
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

    fn tailnet(own: &serde_json::Value) -> Status {
        let mut printed = status(own);
        printed["User"]["8"] = json!({ "LoginName": "eve@example.com" });
        printed["Peer"] = json!({
            "nodekey:1": { "UserID": 7, "DNSName": "Gamma.tail1234.ts.net." },
            "nodekey:2": { "UserID": 8, "DNSName": "eve-laptop.tail1234.ts.net." },
            "nodekey:3": { "UserID": 9, "DNSName": "ci.tail1234.ts.net.", "Tags": ["tag:ci"] },
        });

        read(&printed).unwrap()
    }

    #[test]
    fn the_machines_on_the_tailnet_are_known_by_whether_they_are_this_logins() {
        let status = tailnet(&json!({ "UserID": 7, "DNSName": "delta.tail1234.ts.net." }));

        let whose: Vec<Option<bool>> = ["gamma", "eve-laptop", "ci", "delta", "nowhere"]
            .iter()
            .map(|machine| status.is_own(machine))
            .collect();

        assert_eq!(
            whose,
            [Some(true), Some(false), Some(false), Some(true), None]
        );
    }

    #[test]
    fn no_machine_is_a_tagged_machines_own() {
        let status = tailnet(&json!({
            "UserID": 9,
            "DNSName": "ci-runner.tail1234.ts.net.",
            "Tags": ["tag:ci"],
        }));

        assert_eq!(status.is_own("gamma"), Some(false));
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
    fn a_machine_signed_out_of_tailscale_is_not_connected() {
        let printed = json!({
            "BackendState": "NeedsLogin",
            "Self": { "UserID": 0, "DNSName": "" },
            "CurrentTailnet": null,
        });

        let failure = read(&printed).unwrap_err();

        assert_eq!(
            failure.to_string(),
            "Tailscale is not connected on this machine"
        );
    }

    macro_rules! state_may_pass {
        ($($name:ident: $state:expr => $passes:expr;)*) => {
            $(
                #[test]
                fn $name() {
                    let mut printed =
                        status(&json!({ "UserID": 7, "DNSName": "delta.tail1234.ts.net." }));
                    printed["BackendState"] = json!($state);

                    let failure = read(&printed).unwrap_err();

                    assert_eq!(may_pass(&failure), $passes);
                }
            )*
        };
    }

    state_may_pass! {
        tailscale_with_no_state_yet_may_pass: "NoState" => true;
        tailscale_starting_may_pass: "Starting" => true;
        tailscale_stopped_needs_a_change: "Stopped" => false;
        tailscale_signed_out_needs_a_change: "NeedsLogin" => false;
        tailscale_waiting_for_an_admin_needs_a_change: "NeedsMachineAuth" => false;
        tailscale_in_use_by_another_account_needs_a_change: "InUseOtherUser" => false;
    }

    #[test]
    fn tailscale_still_starting_says_so() {
        let mut printed = status(&json!({ "UserID": 7, "DNSName": "delta.tail1234.ts.net." }));
        printed["BackendState"] = json!("Starting");

        let failure = read(&printed).unwrap_err();

        assert_eq!(
            failure.to_string(),
            "Tailscale on this machine is still starting"
        );
    }

    #[tokio::test]
    async fn a_client_that_does_not_answer_in_time_may_pass() {
        let client = Tailscale {
            program: "/usr/bin/true".into(),
        };

        let failure = client
            .status_before(std::future::ready(()))
            .await
            .unwrap_err();

        assert!(may_pass(&failure), "{failure}");
    }

    #[tokio::test]
    async fn a_client_that_fails_needs_a_change() {
        let failing = Tailscale {
            program: "/usr/bin/false".into(),
        };

        let failure = failing.status().await.unwrap_err();

        assert!(!may_pass(&failure));
    }

    #[tokio::test]
    async fn a_client_that_fails_says_so() {
        let failing = Tailscale {
            program: "/usr/bin/false".into(),
        };

        let failure = failing.status().await.unwrap_err();

        assert_eq!(
            failure.to_string(),
            "Tailscale on this machine failed: exit status: 1"
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_client_that_refuses_says_what_it_said() {
        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join("tailscale");
        std::fs::write(
            &program,
            "#!/bin/sh\necho 'this account may not use Tailscale' >&2\nexit 1\n",
        )
        .unwrap();
        std::fs::set_permissions(
            &program,
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();

        let failure = Tailscale { program }.status().await.unwrap_err();

        assert_eq!(
            failure.to_string(),
            "Tailscale on this machine failed: this account may not use Tailscale"
        );
    }

    #[test]
    fn the_client_is_told_to_answer_as_its_command_line_whatever_this_process_was_told() {
        let client = Tailscale {
            program: STANDALONE.into(),
        };

        let command = client.command(&["status"]);

        assert!(
            command
                .as_std()
                .get_envs()
                .any(|(name, value)| name == "TAILSCALE_BE_CLI" && value == Some("1".as_ref()))
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_client_that_opens_its_app_when_started_outside_a_shell_answers_as_its_command_line()
    {
        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join("tailscale");
        let printed = status(&json!({ "UserID": 7, "DNSName": "delta.tail1234.ts.net." }));
        std::fs::write(
            &program,
            format!(
                "#!/bin/sh\n\
                 [ \"$TAILSCALE_BE_CLI\" = 1 ] || {{ echo 'The Tailscale GUI failed to start'; exit 0; }}\n\
                 printf '%s' '{printed}'\n"
            ),
        )
        .unwrap();
        std::fs::set_permissions(
            &program,
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();
        let app_bundled = Tailscale { program };

        let answered = app_bundled.status().await.unwrap();

        assert_eq!(answered.name, "delta.tail1234.ts.net");
    }

    const STANDALONE: &str = "/Applications/Tailscale.app/Contents/MacOS/tailscale";

    fn located(named: Option<&str>, installed: &[&str]) -> Option<PathBuf> {
        Tailscale::from_environment(
            |variable| {
                assert_eq!(variable, "TRUNK_TAILSCALE");
                named.map(str::to_owned)
            },
            |path| installed.iter().any(|at| std::path::Path::new(at) == path),
        )
        .map(|tailscale| tailscale.program)
    }

    #[test]
    fn the_client_the_variable_names_is_the_one_asked() {
        assert_eq!(
            located(Some("/opt/tailscale"), &[STANDALONE]),
            Some("/opt/tailscale".into())
        );
    }

    #[test]
    fn the_client_the_tailscale_app_holds_is_found_first() {
        assert_eq!(
            located(None, &["/usr/local/bin/tailscale", STANDALONE]),
            Some(STANDALONE.into())
        );
    }

    #[test]
    fn a_client_installed_on_the_path_is_found_where_the_app_holds_none() {
        assert_eq!(
            located(None, &["/opt/homebrew/bin/tailscale"]),
            Some("/opt/homebrew/bin/tailscale".into())
        );
    }

    #[test]
    fn a_machine_with_no_client_installed_has_none() {
        assert_eq!(located(Some(""), &[]), None);
    }

    #[test]
    fn the_macs_are_this_logins_other_macs_with_whether_they_are_online_and_when_last_seen() {
        let mut printed = status(&json!({
            "UserID": 7, "DNSName": "delta.tail1234.ts.net.", "OS": "macOS",
        }));
        printed["User"]["8"] = json!({ "LoginName": "eve@example.com" });
        printed["Peer"] = json!({
            "nodekey:1": {
                "UserID": 7, "DNSName": "m5p.tail1234.ts.net.", "OS": "macOS",
                "Online": true, "LastSeen": "0001-01-01T00:00:00Z",
            },
            "nodekey:2": {
                "UserID": 7, "DNSName": "Gamma.tail1234.ts.net.", "OS": "macOS",
                "Online": false, "LastSeen": "2026-12-08T21:14:03Z",
            },
            "nodekey:3": {
                "UserID": 7, "DNSName": "phone.tail1234.ts.net.", "OS": "iOS", "Online": true,
            },
            "nodekey:4": {
                "UserID": 8, "DNSName": "eve-mac.tail1234.ts.net.", "OS": "macOS", "Online": true,
            },
            "nodekey:5": {
                "UserID": 7, "DNSName": "ci.tail1234.ts.net.", "OS": "macOS",
                "Tags": ["tag:ci"], "Online": true,
            },
        });

        let macs = read(&printed).unwrap().macs;

        assert_eq!(
            macs,
            [
                Mac {
                    name: "gamma".into(),
                    online: false,
                    last_seen: Some("2026-12-08T21:14:03Z".into())
                },
                Mac {
                    name: "m5p".into(),
                    online: true,
                    last_seen: None
                },
            ]
        );
    }

    #[test]
    fn a_tagged_machine_has_no_macs() {
        let mut printed = status(&json!({
            "UserID": 9, "DNSName": "ci-runner.tail1234.ts.net.", "Tags": ["tag:ci"],
        }));
        printed["Peer"] = json!({
            "nodekey:1": { "UserID": 9, "DNSName": "ci-2.tail1234.ts.net.", "OS": "macOS", "Online": true },
        });

        assert_eq!(read(&printed).unwrap().macs, []);
    }
}
