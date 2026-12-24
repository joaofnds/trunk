//! The launch agent that keeps a sharing listener running with no Trunk window open,
//! and where a Trunk must be installed to share.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::app_identity::RELEASED;
use crate::serve::TIME_FOR_SESSIONS;

/// The label launchd knows the listener's job by.
pub(crate) const LABEL: &str = "com.joaofnds.trunk.serve";

/// The loopback port the listener answers on, as a literal, so the port and the Serve
/// target are written from the one number.
macro_rules! listener_port {
    () => {
        47811
    };
}

/// The loopback port the listener answers on, which Serve forwards to. Distinct from
/// every port Serve itself listens on, so the two never collide.
pub(crate) const LISTENER_PORT: u16 = listener_port!();

/// Trunk's listener as Serve reaches it, which Turn On maps the sharing port to
/// behind a secret.
pub(crate) const TARGET: &str = concat!("http://127.0.0.1:", listener_port!());

/// Whether Serve's `target` is Trunk's listener, behind any secret or none.
#[must_use]
pub(crate) fn is_the_listener(target: &str) -> bool {
    target
        .strip_prefix(TARGET)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// How long a stop of the listener is waited on, a little longer than launchd
/// waits before it kills it.
pub(crate) const TIME_TO_STOP: Duration = TIME_FOR_SESSIONS.saturating_add(Duration::from_secs(5));

/// Where the launch agent's plist lives under `home`.
#[must_use]
pub(crate) fn plist_path(home: &Path) -> PathBuf {
    home.join("Library/LaunchAgents")
        .join(format!("{LABEL}.plist"))
}

/// The job launchd runs the listener as.
pub(crate) struct Job<'a> {
    pub program: &'a Path,
    /// The folder the listener keeps its files and store in, which the Trunk that turned
    /// sharing on wrote its secret to.
    pub data: &'a Path,
}

impl Job<'_> {
    /// The plist of the launch agent.
    ///
    /// launchd starts it each time it is loaded, at login among them, and again when it
    /// exits with a failure, such as a crash, no more often than every ten seconds. A
    /// listener that stops on purpose, told to or because the Mac may not share, exits
    /// 0, and launchd leaves it stopped, so a reason that holds cannot loop.
    #[must_use]
    pub(crate) fn plist(&self) -> Vec<u8> {
        let mut agent = plist::Dictionary::new();
        agent.insert("Label".into(), LABEL.into());
        agent.insert(
            "ProgramArguments".into(),
            plist::Value::Array(vec![
                self.program.display().to_string().into(),
                "serve".into(),
                "--port".into(),
                LISTENER_PORT.to_string().into(),
            ]),
        );
        agent.insert("RunAtLoad".into(), true.into());
        let mut keep_alive = plist::Dictionary::new();
        keep_alive.insert("SuccessfulExit".into(), false.into());
        agent.insert("KeepAlive".into(), keep_alive.into());
        // With none, launchd throttles the job's CPU and I/O, and a viewer waits on
        // every command it runs.
        agent.insert("ProcessType".into(), "Interactive".into());
        agent.insert("ExitTimeOut".into(), TIME_FOR_SESSIONS.as_secs().into());
        agent.insert(
            "AssociatedBundleIdentifiers".into(),
            plist::Value::Array(vec![RELEASED.into()]),
        );
        agent.insert("StandardOutPath".into(), "/dev/null".into());
        agent.insert("StandardErrorPath".into(), "/dev/null".into());
        let mut environment = plist::Dictionary::new();
        environment.insert(
            "TRUNK_DATA_DIR".into(),
            self.data.display().to_string().into(),
        );
        agent.insert("EnvironmentVariables".into(), environment.into());

        let mut written = Vec::new();
        plist::Value::Dictionary(agent)
            .to_writer_xml(&mut written)
            .expect("a plist of strings, numbers and booleans writes to memory");
        written
    }
}

/// The program the plist `written` runs, or `None` when it is no plist a [`Job`] writes.
#[must_use]
pub(crate) fn program_of(written: &[u8]) -> Option<PathBuf> {
    let agent: plist::Value = plist::from_bytes(written).ok()?;
    let arguments = agent.as_dictionary()?.get("ProgramArguments")?.as_array()?;

    Some(arguments.first()?.as_string()?.into())
}

/// A Trunk that may share or not.
pub(crate) struct Trunk<'a> {
    pub program: &'a Path,
    /// The identifier it was built under.
    pub identifier: &'a str,
}

impl Trunk<'_> {
    /// Why it may not share, in words a user is shown, or `None` when it may.
    ///
    /// Only the released Trunk installed in `/Applications`, or in `Applications` under
    /// `home`, shares. A Trunk run from anywhere else, such as a disk image or a build
    /// folder, would leave a launch agent naming a program that goes away.
    #[must_use]
    pub(crate) fn refusal_to_share(&self, home: &Path) -> Option<String> {
        let Self {
            program,
            identifier,
        } = *self;
        if identifier != RELEASED {
            return Some(format!(
                "this build of Trunk ({identifier}) is not the released one, which alone shares"
            ));
        }
        let bundle = program.ancestors().find(|ancestor| {
            ancestor
                .extension()
                .is_some_and(|extension| extension == "app")
        });
        let in_applications = bundle.and_then(Path::parent).is_some_and(|folder| {
            folder == Path::new("/Applications") || folder == home.join("Applications")
        });

        (!in_applications).then(|| "Trunk is not installed in Applications".to_owned())
    }
}

#[cfg(test)]
mod tests;
