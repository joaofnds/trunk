//! `trunk serve`: a repository's commands and events on standard input and output.
//!
//! `trunk serve --port <port>` carries such a session for each connection a window on
//! another machine makes through Tailscale Serve. Both speak the messages in `wire`
//! (`docs/decisions/2026-12-02-a-repository-on-another-machine-is-served-by-trunk-beside-it.md`,
//! `docs/decisions/2026-12-03-machines-reach-each-other-through-tailscale-serve.md`).

pub mod accounts;
#[cfg(unix)]
mod arrivals;
#[cfg(unix)]
mod deadlines;
#[cfg(unix)]
mod door;
mod gate;
pub mod last_exit;
mod lines;
#[cfg(unix)]
mod listen;
mod output;
pub mod refusals;
pub mod secret;
mod session;
#[cfg(unix)]
mod signals;
#[cfg(unix)]
mod standard_streams;
pub(crate) mod wire;

pub use session::{Application, Limits, Pace, Session};

#[cfg(unix)]
use std::sync::Arc;
use std::time::Duration;

use trunk_git::environment::Environment;

/// How long a listener's sessions are given to end once it stops listening.
///
/// launchd waits as long for a listener told to stop before it kills it, and a
/// listener whose Trunk was updated waits as long before it starts the new one. A
/// session still running then ends once its command answers, when it finds its
/// viewer gone.
pub const TIME_FOR_SESSIONS: Duration = Duration::from_secs(30);

/// The port of Trunk's Serve mapping, the same on every machine.
pub const SERVE_PORT: u16 = 47801;

/// What `trunk serve` was asked to do.
#[cfg(unix)]
#[derive(Debug, PartialEq, Eq)]
enum Mode {
    /// Serve one session on standard input and output.
    Standard,
    /// Listen on the loopback interface at this port.
    Listen(u16),
}

#[cfg(unix)]
impl Mode {
    /// The mode the words after `serve` ask for, or `None` for words that ask for none.
    fn of(arguments: &[String]) -> Option<Self> {
        match arguments {
            [] => Some(Self::Standard),
            [flag, port] if flag == "--port" => port.parse().ok().map(Self::Listen),
            _ => None,
        }
    }
}

/// Serve standard input and output until the session ends, or listen until told to
/// end, and return the process exit code. `application` builds what a session on standard
/// input answers with.
#[cfg(unix)]
#[must_use]
pub fn run(
    arguments: &[String],
    environment: Environment,
    application: fn(Environment) -> Application,
) -> i32 {
    let Some(mode) = Mode::of(arguments) else {
        eprintln!("usage: trunk serve [--port <port>]");
        return 2;
    };
    let context = crate::context::<crate::headless::Runtime>();
    if let Err(refusal) = crate::app_identity::refuse_unknown(&context.config().identifier) {
        eprintln!("{refusal}");
        return 1;
    }
    let Some(home) = environment.text("HOME") else {
        eprintln!("trunk serve: HOME is not set to a path a message can carry");
        return 1;
    };

    match mode {
        Mode::Standard => {
            standard_streams::serve(&home, application(environment)).unwrap_or_else(|error| {
                eprintln!("trunk serve: {error}");
                1
            })
        }
        Mode::Listen(port) => listen_for_viewers(port, &environment),
    }
}

#[cfg(unix)]
fn listen_for_viewers(port: u16, environment: &Environment) -> i32 {
    let data =
        match trunk_review::reviewdb::data_dir_for(crate::app_identity::RELEASED, environment) {
            Ok(data) => data,
            Err(error) => {
                eprintln!("trunk serve: {}", error.message);
                return 1;
            }
        };
    let last_exit = last_exit::within(&data);
    let variable = |name: &str| environment.text(name);
    let Some(tailscale) =
        crate::tailscale::Tailscale::from_environment(variable, std::path::Path::is_file)
    else {
        let reason =
            "Tailscale is not installed on this machine, and TRUNK_TAILSCALE names no client";
        eprintln!("trunk serve: {reason}");
        last_exit::record(&last_exit, reason);
        // 0, as for every stop the listener means, so launchd does not start it
        // again every ten seconds until Tailscale is installed.
        return 0;
    };
    let secret = secret::Secret::read(&secret::within(&data));
    if secret.is_none() {
        eprintln!("trunk serve: sharing's secret could not be read, so every request is refused");
    }

    let admission = listen::Admission {
        tailscale,
        deadlines: deadlines::Deadlines::from_environment(variable),
        directory: Arc::new(accounts::Directory::from_environment(variable)),
        sessions_at_once: listen::sessions_at_once(variable),
        secret,
        refusals: Arc::new(refusals::Refusals::at(refusals::within(&data))),
    };
    listen::run(port, admission, &last_exit)
}

/// The server ends on a signal, and that is not built for this platform.
#[cfg(not(unix))]
#[must_use]
pub fn run(
    _arguments: &[String],
    _environment: Environment,
    _application: fn(Environment) -> Application,
) -> i32 {
    eprintln!("trunk serve is not supported on this platform yet");
    1
}
