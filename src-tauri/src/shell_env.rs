use std::io::Read;
use std::process::{Child, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::thread::JoinHandle;
use std::time::Duration;

static SHELL_PATH: OnceLock<String> = OnceLock::new();

static RESOLVING: Mutex<Option<JoinHandle<&'static str>>> = Mutex::new(None);

/// The login shell a lookup stopped at its deadline is still waiting on. It is taken
/// before that lookup stops or reaps the shell, so a shell held here has not been
/// reaped and its process group cannot belong to anything else.
static ASKED: Mutex<Option<u32>> = Mutex::new(None);

const PATH_BEGIN: &str = "__TRUNK_PATH_BEGIN__";
const PATH_END: &str = "__TRUNK_PATH_END__";

const LOGIN_SHELL_DEADLINE: Duration = Duration::from_secs(10);

/// Who stops a login shell whose startup files never finish.
#[derive(Clone, Copy)]
enum Stopper {
    /// The lookup, once [`LOGIN_SHELL_DEADLINE`] passes, along with every process
    /// the shell started.
    Deadline,
    /// The caller's process group, which the app stops when a fetch worker's
    /// fetch is cancelled or out of time.
    CallerGroup,
}

/// PATH that matches what the user gets in their terminal.
///
/// GUI apps launched from Finder/Dock inherit launchd's minimal environment
/// (`/usr/bin:/bin:/usr/sbin:/sbin`), so git subprocesses resolve a different
/// `git`/`gpg`/`ssh` than the user's shell does — on this machine the app would
/// pick Apple's `/usr/bin/git` while the terminal uses the Nix `git`. That
/// divergence makes "Pull" behave unlike `git pull`, the exact surprise we want
/// to avoid.
///
/// We recover the real PATH by sourcing the user's login + interactive shell
/// once — the same `.zprofile`/`.zshrc` (etc.) the terminal sources — and
/// reading back `$PATH`. `path_helper` is a fallback: it only knows
/// `/etc/paths(.d)`, orders system dirs first, and never sees a user's package
/// manager.
pub(crate) fn system_path() -> &'static str {
    SHELL_PATH.get_or_init(|| resolve(Stopper::Deadline))
}

/// Resolve [`system_path`] on a thread of its own, so the user's first commit,
/// merge or push does not wait for their shell's startup files.
pub(crate) fn resolve_in_background() {
    let resolving = std::thread::Builder::new()
        .name("shell-path".into())
        .spawn(system_path);
    // Without the thread the first git action resolves the PATH itself.
    *resolving_in_background() = resolving.ok();
}

/// End the lookup [`resolve_in_background`] started, for a process about to exit.
///
/// The lookup is waited for as well, since one that had not started its shell yet
/// would otherwise leave it running.
#[cfg(unix)]
pub(crate) fn end_background() {
    stop_background();
    let resolving = resolving_in_background().take();
    if let Some(resolving) = resolving {
        drop(resolving.join());
    }
}

/// Stop the login shell a lookup is still waiting on, with everything it started, for
/// a process that exits at once and so would leave it running.
#[cfg(unix)]
pub(crate) fn stop_background() {
    // Held while stopping, so the lookup cannot reap the shell in between.
    let asking = asked();
    if let Some(pid) = *asking {
        crate::remote_ops::RemoteProcess::background(pid).stop();
    }
    drop(asking);
}

fn asked() -> MutexGuard<'static, Option<u32>> {
    ASKED
        .lock()
        .expect("no thread panics while it holds the shell being asked")
}

fn resolving_in_background() -> MutexGuard<'static, Option<JoinHandle<&'static str>>> {
    RESOLVING
        .lock()
        .expect("no thread panics while it holds the lookup")
}

/// [`system_path`], when it has already been resolved.
pub(crate) fn resolved_path() -> Option<&'static str> {
    SHELL_PATH.get().map(String::as_str)
}

/// The terminal's PATH for a fetch worker, whose process group the app stops.
#[must_use]
pub(crate) fn worker_path() -> String {
    resolve(Stopper::CallerGroup)
}

#[expect(
    clippy::disallowed_methods,
    reason = "every git Trunk starts waits on this one lookup, from places that hold no environment"
)]
fn resolve(stopper: Stopper) -> String {
    let shell = std::env::var("SHELL").unwrap_or_default();
    if !shell.is_empty()
        && let Some(path) = from_login_shell(&shell, stopper)
    {
        return path;
    }

    eprintln!("the login shell gave no PATH, so git runs without the terminal's PATH");
    #[cfg(target_os = "macos")]
    if let Some(path) = from_path_helper() {
        return path;
    }
    std::env::var("PATH").unwrap_or_default()
}

/// Ask the user's login + interactive shell for its `$PATH`.
///
/// `-l -i -c` sources the same startup files the terminal does (login + rc),
/// then runs the print command and exits — `-c` means it never enters a REPL,
/// so it can't hang on input. Markers bracket the value so any banner the rc
/// files write to stdout is discarded; stderr (job-control chatter under `-i`)
/// is dropped.
fn from_login_shell(shell: &str, stopper: Stopper) -> Option<String> {
    match stopper {
        Stopper::Deadline => ask_login_shell(shell, stopper, |answer| {
            answer.recv_timeout(LOGIN_SHELL_DEADLINE).ok()
        }),
        Stopper::CallerGroup => ask_login_shell(shell, stopper, |answer| answer.recv().ok()),
    }
}

/// Run `shell` for its `$PATH`, with `wait` returning the shell's answer, or
/// `None` once the shell is out of time.
fn ask_login_shell(
    shell: &str,
    stopper: Stopper,
    wait: impl FnOnce(&Receiver<Option<String>>) -> Option<Option<String>>,
) -> Option<String> {
    let script = format!("printf '%s%s%s' '{PATH_BEGIN}' \"$PATH\" '{PATH_END}'");
    let mut command = trunk_git::child::command(shell);
    command
        .args(["-l", "-i", "-c", &script])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(unix)]
    if matches!(stopper, Stopper::Deadline) {
        trunk_git::child::lead_own_session(&mut command);
    }
    // Held across the start, so a stop asked for once the shell is running finds it.
    let mut asking = asked();
    let mut child = command.spawn().ok()?;
    if matches!(stopper, Stopper::Deadline) {
        *asking = Some(child.id());
    }
    drop(asking);

    let stdout = child.stdout.take().expect("the shell's stdout is piped");
    let (sender, answer) = channel();
    let reading = std::thread::Builder::new()
        .name("shell-path-reader".into())
        .spawn(move || drop(sender.send(read_marked_path(stdout))));
    let path = reading.ok().and_then(|_| wait(&answer)).flatten();

    let mut asking = asked();
    asking.take();
    if path.is_none() {
        stop(&mut child, stopper);
    }
    drop(asking);
    reap(child);
    path
}

/// Read the shell's output up to the PATH it prints. Reading on to the end
/// would also wait for any process the startup files leave running in the
/// background, since such a process holds the same output open.
fn read_marked_path(mut stdout: impl Read) -> Option<String> {
    let mut printed = Vec::new();
    let mut chunk = [0; 4096];
    loop {
        match stdout.read(&mut chunk) {
            Ok(0) => return None,
            Ok(read) => printed.extend_from_slice(&chunk[..read]),
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return None,
        }

        if let Some(path) = parse_marked_path(&String::from_utf8_lossy(&printed)) {
            return Some(path);
        }
    }
}

fn stop(child: &mut Child, stopper: Stopper) {
    match stopper {
        Stopper::Deadline => crate::remote_ops::RemoteProcess::background(child.id()).stop(),
        Stopper::CallerGroup => drop(child.kill()),
    }
}

/// Collect the shell's exit status on a thread of its own, since a shell that
/// printed its PATH may still be running its logout files.
fn reap(mut child: Child) {
    let reaping = std::thread::Builder::new()
        .name("shell-path-reaper".into())
        .spawn(move || drop(child.wait()));
    drop(reaping);
}

/// Extract the PATH the shell printed between our markers. Returns `None` when a
/// marker is missing or the value is empty, so `resolve` falls through.
fn parse_marked_path(stdout: &str) -> Option<String> {
    let start = stdout.find(PATH_BEGIN)? + PATH_BEGIN.len();
    let end = start + stdout[start..].find(PATH_END)?;
    let path = &stdout[start..end];
    if path.is_empty() {
        None
    } else {
        Some(path.to_owned())
    }
}

#[cfg(target_os = "macos")]
fn from_path_helper() -> Option<String> {
    let output = trunk_git::child::command("/usr/libexec/path_helper")
        .arg("-s")
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_path_helper_output(&String::from_utf8_lossy(&output.stdout))
}

#[cfg(any(target_os = "macos", test))]
fn parse_path_helper_output(stdout: &str) -> Option<String> {
    // Output format: PATH="<paths>"; export PATH;\n
    let start = stdout.find('"')? + 1;
    let end = start + stdout[start..].find('"')?;
    Some(stdout[start..end].to_owned())
}

#[cfg(test)]
mod tests;
