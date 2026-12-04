//! The Mac sharing runs on: its Tailscale client, its accounts, launchd, and the
//! socket table. Each read here only reads; each change is one the Sharing section
//! asked for.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use super::agent::{LABEL, LISTENER_PORT};
use super::state::{Listener, System};
use crate::serve::SERVE_PORT;
use crate::serve::accounts::{Account, Directory};
use crate::tailscale::{Status, Tailscale};

/// How long each program asked here is given to answer. Each answers from the
/// daemon beside it in well under a second, so one that takes longer is stuck.
const TIME_TO_ANSWER: Duration = Duration::from_secs(5);

const LAUNCHCTL: &str = "/bin/launchctl";
const LSOF: &str = "/usr/sbin/lsof";

/// This Mac, as the account running Trunk sees it.
pub struct Mac {
    tailscale: Option<Tailscale>,
    directory: Directory,
    /// launchd's domain for this account's login session, `gui/<uid>`.
    domain: String,
}

impl Mac {
    /// The Mac `variable` describes: its Tailscale client, and the accounts a test
    /// names in place of dscl's.
    #[must_use]
    pub fn from_environment(variable: impl Fn(&str) -> Option<String>) -> Self {
        // SAFETY: getuid takes nothing and cannot fail.
        #[cfg(unix)]
        let uid = unsafe { libc::getuid() };
        #[cfg(not(unix))]
        let uid = 0;

        Self {
            tailscale: Tailscale::from_environment(&variable, Path::is_file),
            directory: Directory::from_environment(&variable),
            domain: format!("gui/{uid}"),
        }
    }

    fn job(&self) -> String {
        format!("{}/{LABEL}", self.domain)
    }

    fn tailscale_program(&self) -> Result<&Path, String> {
        self.tailscale
            .as_ref()
            .map(Tailscale::program)
            .ok_or_else(|| "Tailscale is not installed on this Mac".to_owned())
    }
}

impl System for Mac {
    async fn tailscale(&self) -> Result<Status, String> {
        let Some(tailscale) = &self.tailscale else {
            return Err("Tailscale is not installed on this Mac".to_owned());
        };
        tailscale.status().await.map_err(|error| error.to_string())
    }

    async fn accounts(&self) -> Result<Vec<Account>, String> {
        self.directory
            .counted(tokio::time::sleep(TIME_TO_ANSWER))
            .await
            .map_err(|error| error.to_string())
    }

    async fn mapping(&self) -> Result<Option<String>, String> {
        let printed = answered(self.tailscale_program()?, &["serve", "status", "--json"]).await?;
        if !printed.status.success() {
            return Err(format!(
                "Tailscale could not say what Serve maps: {}",
                said(&printed)
            ));
        }

        mapped_to(&printed.stdout)
    }

    async fn map(&self, target: &str) -> Result<(), String> {
        let https = format!("--https={SERVE_PORT}");
        // With HTTPS off for the tailnet the client prints where to turn it on and
        // exits 0, so whether it mapped is read back by the caller, not from here.
        let printed = answered(
            self.tailscale_program()?,
            &["serve", "--bg", &https, target],
        )
        .await;
        printed.map(|_| ())
    }

    async fn unmap(&self) -> Result<(), String> {
        let https = format!("--https={SERVE_PORT}");
        let printed = answered(self.tailscale_program()?, &["serve", &https, "off"]).await?;
        succeeded(&printed)
    }

    async fn loaded(&self) -> Result<bool, String> {
        // Only the exit status is read, since `man launchctl` says the output of
        // print is not an interface.
        let printed = answered(Path::new(LAUNCHCTL), &["print", &self.job()]).await?;
        Ok(printed.status.success())
    }

    async fn disabled(&self) -> Result<bool, String> {
        let printed = answered(Path::new(LAUNCHCTL), &["print-disabled", &self.domain]).await?;
        succeeded(&printed)?;
        Ok(is_disabled(&String::from_utf8_lossy(&printed.stdout)))
    }

    async fn bootstrap(&self, plist: &Path) -> Result<(), String> {
        let plist = plist.display().to_string();
        let printed = answered(Path::new(LAUNCHCTL), &["bootstrap", &self.domain, &plist]).await?;
        succeeded(&printed)
    }

    async fn bootout(&self) -> Result<(), String> {
        let printed = answered(Path::new(LAUNCHCTL), &["bootout", &self.job()]).await?;
        succeeded(&printed)
    }

    async fn listener(&self) -> Listener {
        let address = format!("-iTCP@127.0.0.1:{LISTENER_PORT}");
        // lsof reads the socket table through the process's own table, which macOS
        // shows an app with no team identifier, where netstat lists no socket at all.
        let held = answered(Path::new(LSOF), &["-nP", &address, "-sTCP:LISTEN", "-Fp"]).await;
        let pid = held.ok().and_then(|printed| {
            String::from_utf8_lossy(&printed.stdout)
                .lines()
                .find_map(|line| line.strip_prefix('p')?.parse::<u32>().ok())
        });
        if let Some(pid) = pid {
            return executable(pid).map_or_else(
                || Listener::Unseen(format!("process {pid}")),
                Listener::Program,
            );
        }

        let knocked = tokio::time::timeout(
            TIME_TO_ANSWER,
            tokio::net::TcpStream::connect(("127.0.0.1", LISTENER_PORT)),
        )
        .await;
        match knocked {
            Ok(Ok(_)) => Listener::Unseen("a process of another account".to_owned()),
            _ => Listener::Nobody,
        }
    }
}

/// What `program` printed when run with `arguments`, its input closed, once it has
/// exited, or why not.
async fn answered(program: &Path, arguments: &[&str]) -> Result<std::process::Output, String> {
    let name = program
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let running = tokio::process::Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output();
    match tokio::time::timeout(TIME_TO_ANSWER, running).await {
        Err(_) => Err(format!("{name} did not answer in time")),
        Ok(Err(error)) => Err(format!("{name} could not be run: {error}")),
        Ok(Ok(output)) => Ok(output),
    }
}

fn succeeded(printed: &std::process::Output) -> Result<(), String> {
    if printed.status.success() {
        return Ok(());
    }
    Err(said(printed))
}

/// What a program that failed said, or how it ended when it said nothing.
fn said(printed: &std::process::Output) -> String {
    let said = String::from_utf8_lossy(&printed.stderr).trim().to_owned();
    if said.is_empty() {
        return printed.status.to_string();
    }
    said
}

/// What `tailscale serve status --json`, printed as `printed`, maps the sharing port
/// to, or `None` when it maps it to nothing.
fn mapped_to(printed: &[u8]) -> Result<Option<String>, String> {
    let printed: serde_json::Value = serde_json::from_slice(printed)
        .map_err(|_| "Tailscale said something Trunk does not understand about Serve".to_owned())?;
    let suffix = format!(":{SERVE_PORT}");
    let handlers = printed["Web"].as_object().and_then(|web| {
        web.iter()
            .find(|(host, _)| host.ends_with(&suffix))
            .map(|(_, served)| &served["Handlers"])
    });
    if let Some(handlers) = handlers {
        let target = handlers["/"]["Proxy"]
            .as_str()
            .map_or_else(|| handlers.to_string(), str::to_owned);
        return Ok(Some(target));
    }
    let forward = &printed["TCP"][SERVE_PORT.to_string()];
    if forward.is_null() {
        return Ok(None);
    }

    Ok(Some(forward["TCPForward"].as_str().map_or_else(
        || forward.to_string(),
        |to| format!("tcp://{to}"),
    )))
}

/// Whether `printed`, what `launchctl print-disabled` prints, lists the listener's
/// label as turned off.
fn is_disabled(printed: &str) -> bool {
    let quoted = format!("\"{LABEL}\"");
    printed.lines().any(|line| {
        let Some((label, value)) = line.trim().split_once("=>") else {
            return false;
        };
        label.trim() == quoted && matches!(value.trim(), "disabled" | "true")
    })
}

/// The program process `pid` runs, read from the kernel's process table, which
/// every account can read for its own processes.
#[cfg(target_os = "macos")]
fn executable(pid: u32) -> Option<PathBuf> {
    let mut path = vec![0_u8; libc::PROC_PIDPATHINFO_MAXSIZE.unsigned_abs() as usize];
    // SAFETY: proc_pidpath writes at most `path.len()` bytes into `path`, which
    // lives until it returns, and reports how many it wrote.
    let written = unsafe {
        libc::proc_pidpath(
            i32::try_from(pid).ok()?,
            path.as_mut_ptr().cast(),
            u32::try_from(path.len()).ok()?,
        )
    };
    path.truncate(
        usize::try_from(written)
            .ok()
            .filter(|written| *written > 0)?,
    );

    Some(PathBuf::from(String::from_utf8(path).ok()?))
}

#[cfg(not(target_os = "macos"))]
fn executable(pid: u32) -> Option<PathBuf> {
    std::fs::read_link(format!("/proc/{pid}/exe")).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sharing::agent::TARGET;

    #[test]
    fn a_port_serve_maps_to_trunks_listener_reads_as_its_target() {
        let printed = br#"{"TCP":{"443":{"HTTPS":true},"47801":{"HTTPS":true}},"Web":{"m5p.tail1234.ts.net:443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:3773"}}},"m5p.tail1234.ts.net:47801":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:47811"}}}}}"#;

        assert_eq!(mapped_to(printed), Ok(Some(TARGET.to_owned())));
    }

    #[test]
    fn a_port_serve_does_not_map_reads_as_none_whatever_else_it_maps() {
        let printed = br#"{"TCP":{"443":{"HTTPS":true}},"Web":{"m5p.tail1234.ts.net:443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:3773"}}}}}"#;

        assert_eq!(mapped_to(printed), Ok(None));
        assert_eq!(mapped_to(b"{}"), Ok(None));
    }

    #[test]
    fn a_port_forwarded_as_tcp_reads_as_where_it_goes() {
        let printed = br#"{"TCP":{"47801":{"TCPForward":"127.0.0.1:22"}}}"#;

        assert_eq!(
            mapped_to(printed),
            Ok(Some("tcp://127.0.0.1:22".to_owned()))
        );
    }

    #[test]
    fn a_port_mapped_to_files_reads_as_its_handlers() {
        let printed =
            br#"{"Web":{"m5p.tail1234.ts.net:47801":{"Handlers":{"/":{"Path":"/tmp"}}}}}"#;

        assert!(mapped_to(printed).unwrap().unwrap().contains("/tmp"));
    }

    #[test]
    fn a_label_print_disabled_lists_as_disabled_is_turned_off() {
        for printed in [
            "disabled services = {\n\t\"com.joaofnds.trunk.serve\" => disabled\n}\n",
            "disabled services = {\n\t\"com.joaofnds.trunk.serve\" => true\n}\n",
        ] {
            assert!(is_disabled(printed), "{printed}");
        }
    }

    #[test]
    fn a_label_print_disabled_lists_as_enabled_or_not_at_all_is_not_turned_off() {
        for printed in [
            "disabled services = {\n\t\"com.joaofnds.trunk.serve\" => enabled\n}\n",
            "disabled services = {\n\t\"com.joaofnds.trunk.serve.other\" => disabled\n}\n",
            "disabled services = {\n}\n",
        ] {
            assert!(!is_disabled(printed), "{printed}");
        }
    }

    #[test]
    fn this_process_runs_the_program_it_was_started_from() {
        let this = executable(std::process::id()).unwrap();

        assert_eq!(
            this.canonicalize().unwrap(),
            std::env::current_exe().unwrap().canonicalize().unwrap()
        );
    }

    #[cfg(target_os = "macos")]
    #[tokio::test]
    async fn launchctl_print_of_a_label_launchd_has_never_loaded_fails() {
        let mac = Mac::from_environment(|_| None);

        let job = format!("{}/com.joaofnds.trunk.never-loaded", mac.domain);
        let printed = answered(Path::new(LAUNCHCTL), &["print", &job])
            .await
            .unwrap();

        assert!(!printed.status.success());
    }
}
