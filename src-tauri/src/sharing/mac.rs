//! The Mac sharing runs on: its Tailscale client, its accounts, launchd, and the
//! socket table. Each read here only reads; each change is one the Sharing section
//! asked for.

use std::collections::{BTreeMap, HashMap};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::process::Stdio;
use std::time::Duration;

use serde::Deserialize;

use super::agent::{LABEL, LISTENER_PORT, TIME_TO_STOP};
use super::state::{Listener, System};
use crate::serve::SERVE_PORT;
use crate::serve::accounts::{Directory, SignIns};
use crate::tailscale::{Status, Tailscale};

/// How long each program asked here is given to answer. Each answers from the
/// daemon beside it in well under a second, so one that takes longer is stuck.
const TIME_TO_ANSWER: Duration = Duration::from_secs(5);

const NOT_INSTALLED: &str = "Tailscale is not installed on this Mac";

const LAUNCHCTL: &str = "/bin/launchctl";
const LSOF: &str = "/usr/sbin/lsof";

/// What `launchctl print` exits with for a job launchd does not have loaded
/// (`docs/architecture/serve-wire.md`, under Sharing by hand).
const NOT_LOADED: i32 = 113;

/// Makes the deadline of one call when the call starts.
type CallDeadline = fn() -> Pin<Box<dyn Future<Output = ()> + Send>>;

fn time_to_answer() -> Pin<Box<dyn Future<Output = ()> + Send>> {
    Box::pin(tokio::time::sleep(TIME_TO_ANSWER))
}

fn time_to_stop() -> Pin<Box<dyn Future<Output = ()> + Send>> {
    Box::pin(tokio::time::sleep(TIME_TO_STOP))
}

/// This Mac, as the account running Trunk sees it.
pub struct Mac {
    tailscale: Option<Tailscale>,
    directory: Directory,
    /// launchd's domain for this account's login session, `gui/<uid>`.
    domain: String,
    /// The program that asks launchd about the listener's job and changes it.
    job_control: PathBuf,
    lsof: PathBuf,
    listener_port: u16,
    /// The deadline of each call but the one that stops the listener.
    answer_by: CallDeadline,
    /// The deadline of the call that stops the listener, which launchd answers once
    /// the listener has ended its sessions or been killed.
    stop_by: CallDeadline,
    launchd: Launchd,
}

/// Which launchd the Mac asks, which also decides whether it looks at the
/// listener's port.
enum Launchd {
    /// This Mac's.
    Real,
    /// None, as on a test host, which leaves this Mac's launchd and the listener's
    /// port alone: it has no job and starts none, and nothing listens on the port.
    #[cfg(feature = "test-util")]
    Absent,
}

impl Mac {
    /// The Mac `variable` describes: its Tailscale client, and in a build for tests
    /// the accounts a test names in place of dscl's and, with `TRUNK_LAUNCHD` set to
    /// `absent`, a launchd and a listener's port it leaves alone.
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
            job_control: LAUNCHCTL.into(),
            lsof: LSOF.into(),
            listener_port: LISTENER_PORT,
            answer_by: time_to_answer,
            stop_by: time_to_stop,
            launchd: Launchd::from_environment(&variable),
        }
    }

    fn job(&self) -> String {
        format!("{}/{LABEL}", self.domain)
    }

    const fn left_alone(&self) -> bool {
        !matches!(self.launchd, Launchd::Real)
    }

    async fn tailscale_answered(&self, arguments: &[&str]) -> Result<std::process::Output, String> {
        let Some(tailscale) = &self.tailscale else {
            return Err(NOT_INSTALLED.to_owned());
        };

        ran(tailscale.command(arguments), (self.answer_by)()).await
    }
}

impl Launchd {
    fn from_environment(variable: impl Fn(&str) -> Option<String>) -> Self {
        #[cfg(feature = "test-util")]
        if variable("TRUNK_LAUNCHD").as_deref() == Some("absent") {
            return Self::Absent;
        }
        #[cfg(not(feature = "test-util"))]
        let _ = variable;

        Self::Real
    }
}

impl System for Mac {
    async fn tailscale(&self) -> Result<Status, String> {
        let Some(tailscale) = &self.tailscale else {
            return Err(NOT_INSTALLED.to_owned());
        };
        tailscale
            .status_before((self.answer_by)())
            .await
            .map_err(|error| error.to_string())
    }

    async fn sign_ins(&self) -> Result<SignIns, String> {
        self.directory
            .signs_in((self.answer_by)())
            .await
            .map_err(|error| error.to_string())
    }

    async fn mapping(&self) -> Result<Option<String>, String> {
        let printed = self
            .tailscale_answered(&["serve", "status", "--json"])
            .await?;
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
        // exits 0, so whether it mapped is read back by the caller as well.
        let printed = self
            .tailscale_answered(&["serve", "--bg", &https, target])
            .await?;
        succeeded(&printed)
    }

    async fn unmap(&self) -> Result<(), String> {
        let https = format!("--https={SERVE_PORT}");
        // With no path named, `off` removes every handler on the port, a user's
        // own beside Trunk's.
        let printed = self
            .tailscale_answered(&["serve", &https, "--set-path=/", "off"])
            .await?;
        succeeded(&printed)
    }

    async fn loaded(&self) -> Result<bool, String> {
        if self.left_alone() {
            return Ok(false);
        }
        // Only the exit status is read, since `man launchctl` says the output of
        // print is not an interface.
        let printed = answered(
            &self.job_control,
            &["print", &self.job()],
            (self.answer_by)(),
        )
        .await?;
        loaded_from(printed.status.code(), || said(&printed))
    }

    async fn disabled(&self) -> Result<bool, String> {
        if self.left_alone() {
            return Ok(false);
        }
        let printed = answered(
            &self.job_control,
            &["print-disabled", &self.domain],
            (self.answer_by)(),
        )
        .await?;
        succeeded(&printed)?;
        Ok(is_disabled(&String::from_utf8_lossy(&printed.stdout)))
    }

    async fn bootstrap(&self, plist: &Path) -> Result<(), String> {
        if self.left_alone() {
            return Err("this test host's launchd starts no job".to_owned());
        }
        let plist = plist.display().to_string();
        let printed = answered(
            &self.job_control,
            &["bootstrap", &self.domain, &plist],
            (self.answer_by)(),
        )
        .await?;
        succeeded(&printed)
    }

    async fn bootout(&self) -> Result<(), String> {
        if self.left_alone() {
            return Ok(());
        }
        let printed = answered(
            &self.job_control,
            &["bootout", &self.job()],
            (self.stop_by)(),
        )
        .await?;
        succeeded(&printed)
    }

    async fn listener(&self) -> Result<Listener, String> {
        if self.left_alone() {
            return Ok(Listener::Nobody);
        }
        let address = format!("-iTCP@127.0.0.1:{}", self.listener_port);
        // lsof reads the socket table through the process's own table, which macOS
        // shows an app with no team identifier, where netstat lists no socket at all.
        let printed = answered(
            &self.lsof,
            &["-nP", &address, "-sTCP:LISTEN", "-Fp"],
            (self.answer_by)(),
        )
        .await?;

        let Some(pid) = listener_from(&printed)? else {
            return Ok(Listener::Nobody);
        };

        Ok(executable(pid).map_or_else(
            || Listener::Unseen(format!("process {pid}")),
            Listener::Program,
        ))
    }

    async fn port_answers(&self) -> bool {
        if self.left_alone() {
            return false;
        }
        tokio::select! {
            biased;
            () = (self.answer_by)() => false,
            knocked = tokio::net::TcpStream::connect(("127.0.0.1", self.listener_port)) => knocked.is_ok(),
        }
    }

    fn host_name(&self) -> Option<String> {
        kernel_host_name()
            .map(|name| without_local_domain(&name))
            .filter(|name| !name.is_empty())
    }
}

/// `host_name` without the `.local` macOS gives a name on the local network,
/// `ada-studio.local`.
fn without_local_domain(host_name: &str) -> String {
    host_name
        .strip_suffix(".local")
        .unwrap_or(host_name)
        .to_owned()
}

/// This computer's host name, as the kernel holds it, when it can be read.
#[cfg(unix)]
fn kernel_host_name() -> Option<String> {
    let mut name = [0_u8; 256];
    // SAFETY: gethostname writes at most `name.len()` bytes into `name`, which
    // lives until it returns.
    let read = unsafe { libc::gethostname(name.as_mut_ptr().cast(), name.len()) } == 0;
    if !read {
        return None;
    }

    let end = name
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(name.len());
    Some(String::from_utf8_lossy(&name[..end]).into_owned())
}

#[cfg(not(unix))]
fn kernel_host_name() -> Option<String> {
    None
}

/// What `program` printed when run with `arguments`, its input closed, as `ran`
/// tells it.
async fn answered(
    program: &Path,
    arguments: &[&str],
    expired: impl Future<Output = ()>,
) -> Result<std::process::Output, String> {
    let mut command = tokio::process::Command::from(trunk_git::child::command(program));
    command
        .args(arguments)
        .stdin(Stdio::null())
        .kill_on_drop(true);

    ran(command, expired).await
}

/// What `command` printed once it has exited, or why not. One not done by
/// `expired` is killed, and one asked after `expired` is never run.
async fn ran(
    mut command: tokio::process::Command,
    expired: impl Future<Output = ()>,
) -> Result<std::process::Output, String> {
    let name = Path::new(command.as_std().get_program())
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let running = command.output();
    tokio::select! {
        biased;
        () = expired => Err(format!("{name} did not answer in time")),
        output = running => output.map_err(|error| format!("{name} could not be run: {error}")),
    }
}

/// Whether the job `launchctl print` exited with `code` about is loaded, or why
/// that cannot be told from it.
fn loaded_from(code: Option<i32>, said: impl FnOnce() -> String) -> Result<bool, String> {
    match code {
        Some(0) => Ok(true),
        Some(NOT_LOADED) => Ok(false),
        _ => Err(format!(
            "launchd could not say whether the listener's job is loaded: {}",
            said()
        )),
    }
}

/// Who listens on a port, from what `lsof` exited with and printed about it, or why
/// that cannot be told. lsof exits 1 and says nothing when nothing listens.
fn listener_from(printed: &std::process::Output) -> Result<Option<u32>, String> {
    match printed.status.code() {
        Some(0) => Ok(String::from_utf8_lossy(&printed.stdout)
            .lines()
            .find_map(|line| line.strip_prefix('p')?.parse::<u32>().ok())),
        Some(1) if printed.stderr.is_empty() => Ok(None),
        _ => Err(format!(
            "lsof could not list the listener's port: {}",
            said(printed)
        )),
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

/// What `tailscale serve status --json` prints, as far as the sharing port goes.
#[derive(Deserialize)]
struct ServeStatus {
    /// The ports served over HTTP or HTTPS, keyed by `<host>:<port>`.
    #[serde(rename = "Web", default)]
    web: HashMap<String, Served>,
    /// Every port Serve listens on, keyed by its number.
    #[serde(rename = "TCP", default)]
    tcp: HashMap<String, Listened>,
}

#[derive(Deserialize)]
struct Served {
    /// What each path on the port is handed to, keyed by the path.
    #[serde(rename = "Handlers", default)]
    handlers: BTreeMap<String, Handler>,
}

#[derive(Deserialize)]
struct Handler {
    #[serde(rename = "Proxy")]
    proxy: Option<String>,
    #[serde(rename = "Path")]
    path: Option<String>,
}

#[derive(Deserialize)]
struct Listened {
    #[serde(rename = "TCPForward")]
    tcp_forward: Option<String>,
}

/// What `tailscale serve status --json`, printed as `printed`, maps the sharing port
/// to, or `None` when it maps it to nothing.
fn mapped_to(printed: &[u8]) -> Result<Option<String>, String> {
    let status: ServeStatus = serde_json::from_slice(printed)
        .map_err(|_| "Tailscale said something Trunk does not understand about Serve".to_owned())?;
    let suffix = format!(":{SERVE_PORT}");
    let served = status
        .web
        .iter()
        .find(|(host, _)| host.ends_with(&suffix))
        .map(|(_, served)| &served.handlers);
    if let Some(handlers) = served {
        if let Some(proxy) = handlers.get("/").and_then(|root| root.proxy.clone()) {
            return Ok(Some(proxy));
        }
        return Ok(Some(described(handlers)));
    }
    let Some(listened) = status.tcp.get(&SERVE_PORT.to_string()) else {
        return Ok(None);
    };

    Ok(Some(listened.tcp_forward.as_ref().map_or_else(
        || "a port Serve listens on with nothing behind it".to_owned(),
        |to| format!("tcp://{to}"),
    )))
}

/// The handlers of a port that does not proxy its root, as a user is shown them.
fn described(handlers: &BTreeMap<String, Handler>) -> String {
    handlers
        .iter()
        .map(|(mount, handler)| {
            let to = handler
                .proxy
                .as_deref()
                .or(handler.path.as_deref())
                .unwrap_or("text");
            format!("{mount} → {to}")
        })
        .collect::<Vec<_>>()
        .join(", ")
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
    fn a_host_name_on_the_local_network_loses_its_domain() {
        assert_eq!(without_local_domain("ada-studio.local"), "ada-studio");
    }

    #[test]
    fn a_host_name_with_no_domain_stays_as_it_is() {
        assert_eq!(without_local_domain("ada-studio"), "ada-studio");
    }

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
            job_control: "/nowhere/no-launchd".into(),
            ..Mac::from_environment(|name| (name == "TRUNK_TAILSCALE").then(|| named.clone()))
        }
    }

    /// A Tailscale client that writes each call's arguments as a line to `called`
    /// beside it, prints `said` on its error output, and exits with `status`.
    fn stand_in(folder: &Path, said: &str, status: i32) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let program = folder.join("tailscale");
        std::fs::write(
            &program,
            format!(
                "#!/bin/sh\necho \"$*\" >> \"$(dirname \"$0\")/called\"\necho '{said}' >&2\nexit {status}\n"
            ),
        )
        .unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        program
    }

    fn called(folder: &Path) -> Vec<String> {
        std::fs::read_to_string(folder.join("called"))
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect()
    }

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
    fn a_serve_status_of_another_shape_is_not_understood() {
        let printed = br#"{"Web":{"m5p.tail1234.ts.net:47801":{"Handlers":[]}}}"#;

        assert_eq!(
            mapped_to(printed),
            Err("Tailscale said something Trunk does not understand about Serve".to_owned())
        );
    }

    #[test]
    fn a_port_mapped_at_another_path_alone_reads_as_that_handler() {
        let printed = br#"{"Web":{"m5p.tail1234.ts.net:47801":{"Handlers":{"/x":{"Proxy":"http://127.0.0.1:9000"}}}}}"#;

        assert_eq!(
            mapped_to(printed),
            Ok(Some("/x → http://127.0.0.1:9000".to_owned()))
        );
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

    /// What launchd prints of the jobs turned off, with the listener's label as `listed`.
    fn printed_with(listed: &str) -> String {
        format!("disabled services = {{\n\t{listed}\n}}\n")
    }

    #[test]
    fn a_label_print_disabled_lists_as_disabled_is_turned_off() {
        assert!(is_disabled(&printed_with(
            "\"com.joaofnds.trunk.serve\" => disabled"
        )));
    }

    #[test]
    fn a_label_print_disabled_lists_as_true_is_turned_off() {
        assert!(is_disabled(&printed_with(
            "\"com.joaofnds.trunk.serve\" => true"
        )));
    }

    #[test]
    fn a_label_print_disabled_lists_as_enabled_is_not_turned_off() {
        assert!(!is_disabled(&printed_with(
            "\"com.joaofnds.trunk.serve\" => enabled"
        )));
    }

    #[test]
    fn a_label_that_only_starts_with_the_listeners_is_not_the_listeners() {
        assert!(!is_disabled(&printed_with(
            "\"com.joaofnds.trunk.serve.other\" => disabled"
        )));
    }

    #[test]
    fn a_label_print_disabled_does_not_list_is_not_turned_off() {
        assert!(!is_disabled("disabled services = {\n}\n"));
    }

    #[test]
    fn this_process_runs_the_program_it_was_started_from() {
        let this = executable(std::process::id()).unwrap();

        assert_eq!(
            this.canonicalize().unwrap(),
            std::env::current_exe().unwrap().canonicalize().unwrap()
        );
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

        assert_eq!(refused, Err("serve config denied".to_owned()));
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
            status.unwrap_err(),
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

        assert_eq!(mapped, Err("tailscale did not answer in time".to_owned()));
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
            sign_ins.unwrap_err(),
            "macOS did not list its accounts in time"
        );
    }

    #[test]
    fn a_job_print_finds_is_loaded_and_one_it_cannot_find_is_not() {
        assert_eq!(loaded_from(Some(0), String::new), Ok(true));
        assert_eq!(loaded_from(Some(NOT_LOADED), String::new), Ok(false));
    }

    #[test]
    fn a_job_print_fails_on_otherwise_is_not_read_as_unloaded() {
        let failed = loaded_from(Some(5), || "Input/output error".to_owned());

        assert_eq!(
            failed,
            Err(
                "launchd could not say whether the listener's job is loaded: Input/output error"
                    .to_owned()
            )
        );
    }

    #[cfg(target_os = "macos")]
    #[tokio::test]
    async fn the_listener_on_a_port_is_this_process_when_it_holds_the_port() {
        let held = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let mac = Mac {
            listener_port: held.local_addr().unwrap().port(),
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
            listener_port: 0,
            ..with_tailscale(Path::new("/nowhere"))
        };

        assert_eq!(mac.listener().await, Ok(Listener::Nobody));
        assert!(!mac.port_answers().await);
    }

    #[tokio::test]
    async fn a_socket_table_that_cannot_be_read_is_no_listener_but_a_failure() {
        let mac = Mac {
            lsof: "/nowhere/lsof".into(),
            ..with_tailscale(Path::new("/nowhere"))
        };

        let listener = mac.listener().await;

        assert!(
            listener
                .as_ref()
                .is_err_and(|why| why.starts_with("lsof could not be run")),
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
                .is_err_and(|why| why.starts_with("no-launchd could not be run")),
            "{loaded:?}"
        );
    }

    #[cfg(feature = "test-util")]
    #[tokio::test]
    async fn a_mac_a_test_host_leaves_alone_sees_no_listener_on_a_held_port_and_starts_none() {
        let held = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let mac = Mac {
            listener_port: held.local_addr().unwrap().port(),
            ..Mac::from_environment(|name| (name == "TRUNK_LAUNCHD").then(|| "absent".to_owned()))
        };

        assert_eq!(mac.listener().await, Ok(Listener::Nobody));
        assert!(!mac.port_answers().await);
        assert_eq!(mac.loaded().await, Ok(false));
        assert!(mac.bootstrap(Path::new("/nowhere.plist")).await.is_err());
    }
}
