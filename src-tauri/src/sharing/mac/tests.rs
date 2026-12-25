use super::*;
use crate::sharing::agent::TARGET;
use std::path::PathBuf;

fn passed() -> Pin<Box<dyn Future<Output = ()> + Send>> {
    Box::pin(std::future::ready(()))
}

fn never() -> Pin<Box<dyn Future<Output = ()> + Send>> {
    Box::pin(std::future::pending())
}

/// A Mac whose Tailscale client is the program at `tailscale`, with no deadline
/// that passes before a call is answered and a launchd that cannot be run, so no
/// test reaches this Mac's.
fn with_tailscale(tailscale: &Path) -> Mac {
    let named = tailscale.display().to_string();
    Mac {
        answer_by: never,
        stop_by: never,
        launchd: Some(Launchd {
            program: "/nowhere/no-launchd".into(),
            ..Launchd::of_this_account()
        }),
        ..Mac::from_environment(|name| (name == "TRUNK_TAILSCALE").then(|| named.clone()))
    }
}

/// A Tailscale client that writes each call's arguments as a line to `called`
/// beside it, prints `said` on its error output, and exits with `status`.
fn stand_in(folder: &Path, said: &str, status: i32) -> PathBuf {
    program(
        folder.join("tailscale"),
        &format!("echo \"$*\" >> \"$(dirname \"$0\")/called\"\necho '{said}' >&2\nexit {status}"),
    )
}

/// The shell script `steps`, written to `path` as a program that can be run.
fn program(path: PathBuf, steps: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    std::fs::write(&path, format!("#!/bin/sh\n{steps}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();

    path
}

fn called(folder: &Path) -> Vec<String> {
    std::fs::read_to_string(folder.join("called"))
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

#[tokio::test]
async fn mapping_asks_serve_for_the_sharing_ports_root_alone_in_the_background() {
    let folder = tempfile::tempdir().unwrap();
    let mac = with_tailscale(&stand_in(folder.path(), "", 0));

    mac.map(&format!("{TARGET}/0123456789abcdef0123456789abcdef"))
        .await
        .unwrap();
    mac.unmap().await.unwrap();

    assert_eq!(
        called(folder.path()),
        [
            "serve --bg --https=47801 http://127.0.0.1:47811/0123456789abcdef0123456789abcdef",
            "serve --https=47801 --set-path=/ off",
        ]
    );
}

#[tokio::test]
async fn a_mapping_serve_refuses_fails_with_what_tailscale_said() {
    let folder = tempfile::tempdir().unwrap();
    let mac = with_tailscale(&stand_in(folder.path(), "serve config denied", 1));

    let refused = mac.map(TARGET).await;

    assert_eq!(refused.unwrap_err().message, "serve config denied");
}

#[tokio::test]
async fn a_tailscale_status_past_its_deadline_did_not_answer_in_time_and_is_never_run() {
    let folder = tempfile::tempdir().unwrap();
    let mac = Mac {
        answer_by: passed,
        ..with_tailscale(&stand_in(folder.path(), "", 0))
    };

    let status = mac.tailscale().await;

    assert_eq!(
        status.unwrap_err().message,
        "Tailscale on this machine did not answer in time"
    );
    assert!(!folder.path().join("called").exists());
}

#[tokio::test]
async fn a_mapping_past_its_deadline_did_not_answer_in_time_and_is_never_run() {
    let folder = tempfile::tempdir().unwrap();
    let mac = Mac {
        answer_by: passed,
        ..with_tailscale(&stand_in(folder.path(), "", 0))
    };

    let mapped = mac.map(TARGET).await;

    assert_eq!(
        mapped.unwrap_err().message,
        "tailscale did not answer in time"
    );
    assert!(!folder.path().join("called").exists());
}

#[tokio::test]
async fn accounts_past_their_deadline_were_not_listed_in_time() {
    let mac = Mac {
        answer_by: passed,
        ..Mac::from_environment(|_| None)
    };

    let sign_ins = mac.sign_ins().await;

    assert_eq!(
        sign_ins.unwrap_err().message,
        "macOS did not list its accounts in time"
    );
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn the_listener_on_a_port_is_this_process_when_it_holds_the_port() {
    let held = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let mac = Mac {
        listener_port: Some(ListenerPort {
            number: held.local_addr().unwrap().port(),
            ..ListenerPort::trunks()
        }),
        ..with_tailscale(Path::new("/nowhere"))
    };

    let listener = mac.listener().await.unwrap();

    let Listener::Program(program) = listener else {
        panic!("lsof named no program: {listener:?}");
    };
    assert_eq!(
        program.canonicalize().unwrap(),
        std::env::current_exe().unwrap().canonicalize().unwrap()
    );
    assert!(mac.port_answers().await);
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn a_port_nothing_holds_has_no_listener_and_does_not_answer() {
    let mac = Mac {
        listener_port: Some(ListenerPort {
            number: 0,
            ..ListenerPort::trunks()
        }),
        ..with_tailscale(Path::new("/nowhere"))
    };

    assert_eq!(mac.listener().await, Ok(Listener::Nobody));
    assert!(!mac.port_answers().await);
}

/// An `lsof` that finds nothing on the port and warns of a disk that went away meanwhile,
/// unless it is asked for no warnings.
const WARNING_LSOF: &str = r#"case " $* " in
*" -w "*) ;;
*) echo "lsof: WARNING: can't stat() hfs file system /Volumes/gone" >&2 ;;
esac
exit 1"#;

#[tokio::test]
async fn a_disk_that_goes_away_during_the_look_leaves_the_port_with_no_listener() {
    let folder = tempfile::tempdir().unwrap();
    let mac = Mac {
        listener_port: Some(ListenerPort {
            lsof: program(folder.path().join("lsof"), WARNING_LSOF),
            ..ListenerPort::trunks()
        }),
        ..with_tailscale(Path::new("/nowhere"))
    };

    assert_eq!(mac.listener().await, Ok(Listener::Nobody));
}

#[tokio::test]
async fn a_socket_table_that_cannot_be_read_is_no_listener_but_a_failure() {
    let mac = Mac {
        listener_port: Some(ListenerPort {
            lsof: "/nowhere/lsof".into(),
            ..ListenerPort::trunks()
        }),
        ..with_tailscale(Path::new("/nowhere"))
    };

    let listener = mac.listener().await;

    assert!(
        listener
            .as_ref()
            .is_err_and(|why| why.message.starts_with("lsof could not be run")),
        "{listener:?}"
    );
}

#[tokio::test]
async fn a_mac_these_tests_build_never_reaches_this_macs_launchd() {
    let mac = with_tailscale(Path::new("/nowhere"));

    let loaded = mac.loaded().await;

    assert!(
        loaded
            .as_ref()
            .is_err_and(|why| why.message.starts_with("no-launchd could not be run")),
        "{loaded:?}"
    );
}

#[cfg(feature = "test-util")]
#[tokio::test]
async fn a_mac_a_test_host_leaves_alone_sees_no_listener_and_starts_none() {
    let mac = Mac::from_environment(|name| (name == "TRUNK_LAUNCHD").then(|| "absent".to_owned()));

    assert_eq!(mac.listener().await, Ok(Listener::Nobody));
    assert!(!mac.port_answers().await);
    assert_eq!(mac.loaded().await, Ok(false));
    assert!(mac.bootstrap(Path::new("/nowhere.plist")).await.is_err());
}
