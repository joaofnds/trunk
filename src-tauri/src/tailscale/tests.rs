use super::*;
use serde_json::json;
use std::collections::HashMap;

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

fn read(printed: &serde_json::Value) -> Result<Status, NoStatus> {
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

                    assert_eq!(failure.may_pass(), $passes);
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

    assert!(failure.may_pass(), "{failure}");
}

#[tokio::test]
async fn a_client_that_fails_needs_a_change() {
    let failing = Tailscale {
        program: "/usr/bin/false".into(),
    };

    let failure = failing.status().await.unwrap_err();

    assert!(!failure.may_pass());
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
async fn a_client_that_opens_its_app_when_started_outside_a_shell_answers_as_its_command_line() {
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
