//! How sharing stands on this Mac, and the steps that turn it on and off.
//!
//! Each piece sharing is made of is read, and each step taken, through `System`,
//! which the app runs against the Mac and a test runs against a fake.

use std::future::Future;
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::agent::{self, TARGET};
use crate::serve::accounts::{OthersSignIn, SignIns};
use crate::serve::secret::Secret;
use crate::serve::{TIME_FOR_SESSIONS, last_exit};
use crate::tailscale::Status;

/// Which process of this account listens on the listener's port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Listener {
    Nobody,
    /// A process running the program at the path.
    Program(PathBuf),
    /// A process whose program cannot be read, described as far as it can be.
    Unseen(String),
}

/// What the Mac tells about each piece of sharing, and what changes them.
pub(crate) trait System: Sync {
    /// How this machine stands on its tailnet.
    fn tailscale(&self) -> impl Future<Output = Result<Status, String>> + Send;
    /// Who can sign in to this Mac.
    fn sign_ins(&self) -> impl Future<Output = Result<SignIns, String>> + Send;
    /// What Serve maps the sharing port to, if anything.
    fn mapping(&self) -> impl Future<Output = Result<Option<String>, String>> + Send;
    /// Map the sharing port to `target`.
    fn map(&self, target: &str) -> impl Future<Output = Result<(), String>> + Send;
    /// Remove the sharing port's mapping, and no other.
    fn unmap(&self) -> impl Future<Output = Result<(), String>> + Send;
    /// Whether launchd has the listener's job loaded, which it has until the job's
    /// process has ended.
    fn loaded(&self) -> impl Future<Output = Result<bool, String>> + Send;
    /// Whether the user turned the job off in Login Items.
    fn disabled(&self) -> impl Future<Output = Result<bool, String>> + Send;
    /// Load the job the plist at `plist` describes.
    fn bootstrap(&self, plist: &Path) -> impl Future<Output = Result<(), String>> + Send;
    /// Unload the job, which stops the listener.
    fn bootout(&self) -> impl Future<Output = Result<(), String>> + Send;
    /// Which process of this account listens on the listener's port.
    fn listener(&self) -> impl Future<Output = Result<Listener, String>> + Send;
    /// Whether anything accepts a connection on the listener's port, which tells a
    /// process of another account, which `listener` cannot see, from none.
    fn port_answers(&self) -> impl Future<Output = bool> + Send;
    /// This Mac's name on its local network, without the `.local` that network adds,
    /// when the kernel gives one.
    fn host_name(&self) -> Option<String>;
}

/// Where sharing keeps its files, and the Trunk that would share.
#[derive(Debug, Clone)]
pub struct Places {
    pub plist: PathBuf,
    /// The folder the listener keeps its files and store in.
    pub data: PathBuf,
    pub last_exit: PathBuf,
    /// The log of why the listener refused each connection.
    pub refusals: PathBuf,
    /// The secret the listener admits requests by.
    pub secret: PathBuf,
    /// This Trunk's program, which the plist names when it turns sharing on.
    pub program: PathBuf,
    /// Why this Trunk cannot share, if it cannot: it is another build than the
    /// released one, or it is not installed in Applications.
    pub cannot_share: Option<String>,
}

/// The system Trunk runs on, as far as sharing goes.
#[derive(Debug, Clone)]
pub enum Host {
    /// A Mac, with sharing's files at these places.
    Mac(Places),
    /// A system other than macOS, where sharing is not built.
    OtherSystem,
}

/// How sharing stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// Trunk runs on a system other than macOS, where sharing is not built.
    OtherSystem,
    /// This Mac cannot share, for every reason listed.
    Unavailable,
    /// The sharing port maps to something other than Trunk's listener.
    BlockedByMapping,
    /// Something other than Trunk's listener holds the listener's port.
    BlockedBySquatter,
    /// The user turned the listener off in Login Items.
    TurnedOffInLoginItems,
    Off,
    On,
    /// The plist and the mapping are there, and no Trunk listener answers.
    OnNotAnswering,
    /// Some of the plist, the job, the listener and the mapping are there.
    PartlyOn,
}

/// This Mac, as the Sharing section names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Machine {
    /// The first label of its name on the tailnet, or its host name off a tailnet.
    pub name: String,
}

impl Machine {
    /// This Mac as `tailnet_name` names it, or as `host_name` does when Tailscale
    /// gives no name, or nothing when neither names it.
    fn named(
        tailnet_name: Option<String>,
        host_name: impl FnOnce() -> Option<String>,
    ) -> Option<Self> {
        let name = tailnet_name
            .as_deref()
            .map(crate::tailscale::short_name)
            .filter(|label| !label.is_empty())
            .or_else(host_name)
            .filter(|name| !name.is_empty())?;

        Some(Self { name })
    }
}

/// How sharing stands, with everything the Sharing section shows of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub kind: Kind,
    /// Why this Mac cannot share, one for each cause.
    pub reasons: Vec<String>,
    /// What the sharing port maps to, when it blocks sharing.
    pub mapping: Option<String>,
    /// What holds the listener's port, when it blocks sharing.
    pub squatter: Option<String>,
    /// Why the listener stopped, when sharing is on and nothing answers.
    pub stopped: Option<String>,
    pub can_turn_on: bool,
    pub can_turn_off: bool,
    /// This Mac, on a Mac that Tailscale or its network names.
    pub machine: Option<Machine>,
    /// How long a push still running when sharing turns off has before it is cut.
    pub cut_after_seconds: u64,
}

/// Read how sharing stands on `host`, whose pieces `system` reads.
pub(crate) async fn read(system: &impl System, host: &Host) -> State {
    match host {
        Host::Mac(places) => read_mac(system, places).await,
        Host::OtherSystem => State {
            kind: Kind::OtherSystem,
            reasons: Vec::new(),
            mapping: None,
            squatter: None,
            stopped: None,
            can_turn_on: false,
            can_turn_off: false,
            machine: None,
            cut_after_seconds: TIME_FOR_SESSIONS.as_secs(),
        },
    }
}

/// Read how sharing stands on the Mac `system` reads, with its files at `places`.
async fn read_mac(system: &impl System, places: &Places) -> State {
    let seen = look(system, places).await;

    let kind = seen.kind();
    let stopped = (kind == Kind::OnNotAnswering).then(|| {
        last_exit::read(&places.last_exit).unwrap_or_else(|| "the listener stopped".to_owned())
    });

    State {
        kind,
        can_turn_on: matches!(kind, Kind::Off | Kind::OnNotAnswering | Kind::PartlyOn),
        can_turn_off: seen.pieces().iter().any(|piece| *piece),
        reasons: seen.reasons,
        mapping: seen.mapping.filter(|_| kind == Kind::BlockedByMapping),
        squatter: seen.squatter.filter(|_| kind == Kind::BlockedBySquatter),
        stopped,
        machine: Machine::named(seen.tailnet_name, || system.host_name()),
        cut_after_seconds: TIME_FOR_SESSIONS.as_secs(),
    }
}

/// What a look at the Mac found of sharing, before it is read as a state.
struct Seen {
    /// Why this Mac cannot share, one for each cause, a look that failed among them.
    reasons: Vec<String>,
    /// This Mac's name on its tailnet, when Tailscale says it.
    tailnet_name: Option<String>,
    plist: bool,
    loaded: bool,
    disabled: bool,
    /// Whether the job launchd holds runs the listener on the port.
    trunks_listener: bool,
    /// What else holds the listener's port.
    squatter: Option<String>,
    mapping: Option<String>,
    /// Whether the port maps to Trunk's listener, behind any secret.
    trunks_mapping: bool,
    /// Whether it maps to the listener behind the secret the listener admits by.
    mapped_to_admitted: bool,
}

impl Seen {
    /// The pieces sharing is made of, each there or not.
    const fn pieces(&self) -> [bool; 4] {
        [
            self.plist,
            self.loaded,
            self.trunks_listener,
            self.trunks_mapping,
        ]
    }

    fn kind(&self) -> Kind {
        let pieces = self.pieces();
        if !self.reasons.is_empty() {
            Kind::Unavailable
        } else if self.mapping.is_some() && !self.trunks_mapping {
            Kind::BlockedByMapping
        } else if self.squatter.is_some() {
            Kind::BlockedBySquatter
        } else if self.disabled {
            Kind::TurnedOffInLoginItems
        } else if pieces.iter().all(|piece| !piece) {
            Kind::Off
        } else if pieces.iter().all(|piece| *piece) && self.mapped_to_admitted {
            Kind::On
        } else if self.plist && self.mapped_to_admitted && !self.trunks_listener {
            Kind::OnNotAnswering
        } else {
            Kind::PartlyOn
        }
    }
}

/// Look at each piece of sharing on the Mac `system` reads, with its files at
/// `places`, and at what keeps this Mac from sharing.
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
async fn look(system: &impl System, places: &Places) -> Seen {
    let mut reasons = Vec::new();
    let tailscale = system.tailscale().await;
    let tailnet_name = tailscale.as_ref().ok().map(|status| status.name.clone());
    match &tailscale {
        Err(why) => reasons.push(why.clone()),
        Ok(status) => {
            if status.login.is_none() {
                reasons
                    .push("this Mac is tagged in Tailscale, so it belongs to no login".to_owned());
            }
            if !status.magic_dns {
                reasons.push("MagicDNS is off for this tailnet".to_owned());
            }
            if !status.https {
                reasons.push("HTTPS certificates are off for this tailnet".to_owned());
            }
        }
    }
    match system.sign_ins().await.map(|signs_in| signs_in.others()) {
        Err(why) => reasons.push(why),
        Ok(None) => {}
        Ok(Some(OthersSignIn::Accounts(names))) => reasons.push(format!(
            "more than one account can sign in to this Mac: {}",
            names.join(", ")
        )),
        Ok(Some(others @ OthersSignIn::Directories(_))) => reasons.push(others.to_string()),
    }
    if let Some(why) = &places.cannot_share {
        reasons.push(why.clone());
    }

    let plist = std::fs::read(&places.plist).ok();
    let named = plist.as_deref().and_then(agent::program_of);
    let mapping = match tailscale {
        Ok(_) => system.mapping().await.unwrap_or_else(|why| {
            reasons.push(why);
            None
        }),
        Err(_) => None,
    };
    let loaded = system.loaded().await.unwrap_or_else(|why| {
        reasons.push(why);
        false
    });
    let disabled = system.disabled().await.unwrap_or_else(|why| {
        reasons.push(why);
        false
    });
    let listener = match system.listener().await {
        Ok(Listener::Nobody) if system.port_answers().await => {
            Listener::Unseen("a process of another account".to_owned())
        }
        Ok(listener) => listener,
        Err(why) => {
            reasons.push(why);
            Listener::Nobody
        }
    };

    let trunks_listener = loaded && is_trunks(&listener, places, named.as_deref());
    let admitted = Secret::read(&places.secret).map(|secret| secret.target(TARGET));
    Seen {
        squatter: match listener {
            Listener::Program(program) if !trunks_listener => Some(program.display().to_string()),
            Listener::Unseen(what) => Some(what),
            _ => None,
        },
        trunks_mapping: mapping.as_deref().is_some_and(agent::is_the_listener),
        mapped_to_admitted: mapping.is_some() && mapping == admitted,
        reasons,
        tailnet_name,
        plist: plist.is_some(),
        loaded,
        disabled,
        trunks_listener,
        mapping,
    }
}

/// Run `step`, a Turn On or a Turn Off, once no other step is running, so two
/// steps never interleave, whichever windows asked for them.
pub(crate) async fn one_at_a_time<T>(step: impl Future<Output = T>) -> T {
    static STEPPING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _stepping = STEPPING.lock().await;

    step.await
}

/// What a step waits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wait {
    /// The listener's process ending, once launchd was told to stop it.
    Stopping,
    /// The listener answering, once launchd started it.
    Listening,
}

/// How a step paces its looks at what it waits on, and when it gives up.
pub(crate) struct Waits<LookAgain, Deadline> {
    /// Passes between two looks.
    pub look_again: LookAgain,
    /// Passes when the wait it is asked for is over, counted from when it is asked.
    pub deadline: Deadline,
}

/// Turn sharing on: whatever runs of it stopped first, so the files a listener
/// reads are written only once none runs, then the listener, so the mapping never
/// points at nothing, admitting only requests whose path starts with `secret`, and
/// then the mapping behind it.
///
/// # Errors
///
/// Returns why in words a user is shown, with sharing left as far as it got, which
/// Turn Off cleans up.
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
pub(crate) async fn turn_on<Paused, Expired>(
    system: &impl System,
    host: &Host,
    secret: &Secret,
    waits: &Waits<impl Fn() -> Paused + Sync, impl Fn(Wait) -> Expired + Sync>,
) -> Result<State, String>
where
    Paused: Future<Output = ()> + Send,
    Expired: Future<Output = ()> + Send,
{
    let before = read(system, host).await;
    let Host::Mac(places) = host else {
        return Err(format!("Sharing cannot be turned on: {}", refusal(&before)));
    };
    if !before.can_turn_on {
        return Err(format!("Sharing cannot be turned on: {}", refusal(&before)));
    }

    if system
        .mapping()
        .await?
        .is_some_and(|mapped| agent::is_the_listener(&mapped))
    {
        system.unmap().await?;
    }
    if system.loaded().await? {
        system.bootout().await?;
        if !released(system, waits).await? {
            return Err("The listener that was running did not stop in time".to_owned());
        }
    }

    secret
        .write(&places.secret)
        .map_err(|error| format!("The listener's secret could not be written: {error}"))?;
    if let Some(folder) = places.plist.parent() {
        std::fs::create_dir_all(folder).map_err(|error| {
            format!("The folder for the launch agent could not be made: {error}")
        })?;
    }
    std::fs::write(&places.plist, agent::written(&places.program, &places.data))
        .map_err(|error| format!("The launch agent could not be written: {error}"))?;
    removed(&places.last_exit).map_err(|error| {
        format!("The listener's last exit, from an earlier run, could not be removed: {error}")
    })?;
    system.bootstrap(&places.plist).await?;

    let listening = &Listener::Program(places.program.clone());
    let answering = move || async move { Ok(system.listener().await? == *listening) };
    if !until(
        answering,
        &waits.look_again,
        (waits.deadline)(Wait::Listening),
    )
    .await?
    {
        let why = last_exit::read(&places.last_exit)
            .unwrap_or_else(|| "it did not start in time".to_owned());
        return Err(format!("The listener is not answering: {why}"));
    }

    let target = secret.target(TARGET);
    system.map(&target).await?;
    if system.mapping().await? != Some(target) {
        return Err(
            "Tailscale did not map the port, so check that HTTPS is on for this tailnet in its admin console"
                .to_owned(),
        );
    }

    Ok(read(system, host).await)
}

/// What Turn Off did, and each piece it could not remove.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnedOff {
    pub state: State,
    pub left: Vec<String>,
}

/// Turn sharing off: the mapping first, so no viewer reaches a listener being
/// stopped, then the job, and the listener's files once launchd has released the
/// job, which it does once the job's process has ended, so the last exit that
/// process writes as it ends is removed with them. Each piece is removed when it is
/// there, whatever happened to the others.
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
pub(crate) async fn turn_off<Paused, Expired>(
    system: &impl System,
    host: &Host,
    waits: &Waits<impl Fn() -> Paused + Sync, impl Fn(Wait) -> Expired + Sync>,
) -> TurnedOff
where
    Paused: Future<Output = ()> + Send,
    Expired: Future<Output = ()> + Send,
{
    let Host::Mac(places) = host else {
        return TurnedOff {
            state: read(system, host).await,
            left: Vec::new(),
        };
    };

    let mut left = Vec::new();
    match system.mapping().await {
        Ok(Some(target)) if agent::is_the_listener(&target) => {
            if let Err(why) = system.unmap().await {
                left.push(format!("the Serve mapping: {why}"));
            }
        }
        Ok(_) => {}
        Err(why) => left.push(format!("the Serve mapping: {why}")),
    }

    let job_gone = match system.loaded().await {
        Ok(false) => true,
        Ok(true) => match system.bootout().await {
            Err(why) => {
                left.push(format!("the listener's job: {why}"));
                false
            }
            Ok(()) => match released(system, waits).await {
                Ok(true) => true,
                Ok(false) => {
                    left.push("the listener, which did not stop in time".to_owned());
                    false
                }
                Err(why) => {
                    left.push(format!("the listener's job: {why}"));
                    false
                }
            },
        },
        Err(why) => {
            left.push(format!("the listener's job: {why}"));
            false
        }
    };
    if job_gone {
        for (piece, path) in [
            ("the launch agent", &places.plist),
            ("the listener's last exit", &places.last_exit),
            ("the listener's refusals", &places.refusals),
            ("the listener's secret", &places.secret),
        ] {
            if let Err(error) = removed(path) {
                left.push(format!("{piece}: {error}"));
            }
        }
    }

    TurnedOff {
        state: read(system, host).await,
        left,
    }
}

/// Whether launchd comes to release the listener's job, told to stop it, before
/// the wait for it to stop is over.
async fn released<Paused, Expired>(
    system: &impl System,
    waits: &Waits<impl Fn() -> Paused + Sync, impl Fn(Wait) -> Expired + Sync>,
) -> Result<bool, String>
where
    Paused: Future<Output = ()> + Send,
    Expired: Future<Output = ()> + Send,
{
    let unloaded = move || async move { Ok(!system.loaded().await?) };

    until(
        unloaded,
        &waits.look_again,
        (waits.deadline)(Wait::Stopping),
    )
    .await
}

/// Remove the file at `path`, which is no error when there is none.
fn removed(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Whether `listener` runs this Trunk's program, or the program the plist names
/// when it is `named`.
fn is_trunks(listener: &Listener, places: &Places, named: Option<&Path>) -> bool {
    match listener {
        Listener::Program(program) => program == &places.program || named == Some(program),
        _ => false,
    }
}

/// Whether `looked` comes to say yes before `expired`, looking again each time
/// `look_again` passes, or why a look could not tell.
async fn until<Looked, Paused>(
    looked: impl Fn() -> Looked + Send,
    look_again: &(impl Fn() -> Paused + Sync),
    expired: impl Future<Output = ()> + Send,
) -> Result<bool, String>
where
    Looked: Future<Output = Result<bool, String>> + Send,
    Paused: Future<Output = ()> + Send,
{
    tokio::pin!(expired);
    loop {
        if looked().await? {
            return Ok(true);
        }
        tokio::select! {
            biased;
            () = &mut expired => return Ok(false),
            () = look_again() => {}
        }
    }
}

/// Why `state` offers no Turn On, in words a user is shown.
fn refusal(state: &State) -> String {
    match state.kind {
        Kind::OtherSystem => "sharing is available on macOS".to_owned(),
        Kind::Unavailable => state.reasons.join(", "),
        Kind::BlockedByMapping => "the sharing port is mapped to something else".to_owned(),
        Kind::BlockedBySquatter => "something else holds the listener's port".to_owned(),
        Kind::TurnedOffInLoginItems => "it is turned off in Login Items".to_owned(),
        Kind::On => "it is on".to_owned(),
        Kind::Off | Kind::OnNotAnswering | Kind::PartlyOn => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::future::{Pending, Ready};
    use std::pin::Pin;
    use std::sync::Mutex;
    use std::task::{Context, Poll, Waker};

    use super::*;
    use crate::serve::accounts::Account;

    const PROGRAM: &str = "/Applications/Trunk.app/Contents/MacOS/trunk";
    /// This Mac's name on its local network, as the fake tells it.
    const HOST_NAME: &str = "ada-studio";

    /// A Mac as the fake shows it, and what its launchd and Serve do when asked.
    #[derive(Clone)]
    struct Mac {
        tailscale: Result<Status, String>,
        /// Its name on its local network, when the kernel gives one.
        host_name: Option<&'static str>,
        accounts: Vec<&'static str>,
        /// The node of each directory server it also signs accounts in from.
        directories: Vec<&'static str>,
        mapping: Option<String>,
        loaded: bool,
        disabled: bool,
        listener: Listener,
        /// Whether a process of another account, which no look at the listener
        /// sees, accepts connections on its port.
        another_account_listens: bool,
        /// Whether loading the job starts the listener.
        starts: bool,
        /// Whether unloading the job stops it.
        stops: bool,
        /// Whether `tailscale serve` maps the port when asked.
        maps: bool,
        /// How many looks at the listener, once the job is loaded, find it not yet
        /// answering.
        looks_to_answer: usize,
        /// How many looks at the job, once it is unloaded, find it still loaded
        /// while its process ends its sessions.
        looks_to_end: usize,
        /// The last exit the listener writes as its process ends.
        exits_with: Option<&'static str>,
        /// The calls that fail.
        failing: &'static [&'static str],
        /// Who listened on the listener's port when Serve mapped the sharing port.
        listening_when_mapped: Option<Listener>,
    }

    /// A machine signed in to a tailnet that names machines and certifies them.
    fn connected() -> Status {
        Status {
            login: Some("ada@example.com".into()),
            name: "delta.tail1234.ts.net".into(),
            suffix: "tail1234.ts.net".into(),
            machines: HashMap::new(),
            addresses: Vec::new(),
            magic_dns: true,
            https: true,
            macs: Vec::new(),
        }
    }

    fn sharable() -> Mac {
        Mac {
            tailscale: Ok(connected()),
            host_name: Some(HOST_NAME),
            accounts: vec!["ada"],
            directories: Vec::new(),
            mapping: None,
            loaded: false,
            disabled: false,
            listener: Listener::Nobody,
            another_account_listens: false,
            starts: true,
            stops: true,
            maps: true,
            looks_to_answer: 0,
            looks_to_end: 0,
            exits_with: None,
            failing: &[],
            listening_when_mapped: None,
        }
    }

    /// A listener on its way up or down, and how many more looks it takes.
    #[derive(Default)]
    struct Underway {
        answering: Option<(PathBuf, usize)>,
        ending: Option<usize>,
    }

    struct Fake {
        mac: Mutex<Mac>,
        underway: Mutex<Underway>,
        calls: Mutex<Vec<&'static str>>,
        /// Where the listener writes its last exit.
        last_exit: Option<PathBuf>,
    }

    impl Fake {
        fn of(mac: Mac) -> Self {
            Self {
                mac: Mutex::new(mac),
                underway: Mutex::new(Underway::default()),
                calls: Mutex::new(Vec::new()),
                last_exit: None,
            }
        }

        fn writing_its_last_exit_to(mut self, path: &Path) -> Self {
            self.last_exit = Some(path.to_owned());
            self
        }

        fn mac(&self) -> std::sync::MutexGuard<'_, Mac> {
            self.mac.lock().unwrap()
        }

        fn called(&self, call: &'static str) -> Result<(), String> {
            self.calls.lock().unwrap().push(call);
            self.answered(call)
        }

        fn answered(&self, call: &'static str) -> Result<(), String> {
            if self.mac().failing.contains(&call) {
                return Err(format!("{call} failed"));
            }
            Ok(())
        }

        fn calls(&self) -> Vec<&'static str> {
            self.calls.lock().unwrap().clone()
        }

        /// The listener's process ends, writing its last exit as the real one does.
        fn ended(&self, mac: &mut Mac) {
            mac.loaded = false;
            if let (Some(path), Some(reason)) = (&self.last_exit, mac.exits_with) {
                last_exit::write(path, reason).unwrap();
            }
        }
    }

    impl System for Fake {
        fn tailscale(&self) -> impl Future<Output = Result<Status, String>> + Send {
            std::future::ready(self.mac().tailscale.clone())
        }

        fn sign_ins(&self) -> impl Future<Output = Result<SignIns, String>> + Send {
            if let Err(why) = self.answered("accounts") {
                return std::future::ready(Err(why));
            }
            let mac = self.mac().clone();
            let sign_ins = SignIns {
                accounts: mac
                    .accounts
                    .iter()
                    .zip(501..)
                    .map(|(name, uid)| Account {
                        name: (*name).to_owned(),
                        uid: Some(uid),
                    })
                    .collect(),
                directories: mac
                    .directories
                    .iter()
                    .map(|&node| node.to_owned())
                    .collect(),
            };

            std::future::ready(Ok(sign_ins))
        }

        fn mapping(&self) -> impl Future<Output = Result<Option<String>, String>> + Send {
            std::future::ready(
                self.answered("mapping")
                    .map(|()| self.mac().mapping.clone()),
            )
        }

        fn map(&self, target: &str) -> impl Future<Output = Result<(), String>> + Send {
            let called = self.called("map");
            if called.is_ok() {
                let mut mac = self.mac();
                mac.listening_when_mapped = Some(mac.listener.clone());
                if mac.maps {
                    mac.mapping = Some(target.to_owned());
                }
            }
            std::future::ready(called)
        }

        fn unmap(&self) -> impl Future<Output = Result<(), String>> + Send {
            let called = self.called("unmap");
            if called.is_ok() {
                self.mac().mapping = None;
            }
            std::future::ready(called)
        }

        fn loaded(&self) -> impl Future<Output = Result<bool, String>> + Send {
            if let Err(why) = self.answered("loaded") {
                return std::future::ready(Err(why));
            }
            let mut underway = self.underway.lock().unwrap();
            let mut mac = self.mac();
            match underway.ending {
                Some(0) => {
                    underway.ending = None;
                    self.ended(&mut mac);
                }
                Some(looks) => underway.ending = Some(looks - 1),
                None => {}
            }
            drop(underway);
            let loaded = mac.loaded;
            drop(mac);
            std::future::ready(Ok(loaded))
        }

        fn disabled(&self) -> impl Future<Output = Result<bool, String>> + Send {
            std::future::ready(self.answered("disabled").map(|()| self.mac().disabled))
        }

        fn bootstrap(&self, plist: &Path) -> impl Future<Output = Result<(), String>> + Send {
            let mut called = self.called("bootstrap");
            if called.is_ok() && self.mac().loaded {
                called = Err("the job is still loaded".to_owned());
            }
            if called.is_ok() {
                let program = agent::program_of(&std::fs::read(plist).unwrap()).unwrap();
                let mut mac = self.mac();
                mac.loaded = true;
                if !mac.starts {
                    self.ended(&mut mac);
                } else if mac.looks_to_answer == 0 {
                    mac.listener = Listener::Program(program);
                } else {
                    self.underway.lock().unwrap().answering = Some((program, mac.looks_to_answer));
                }
            }
            std::future::ready(called)
        }

        fn bootout(&self) -> impl Future<Output = Result<(), String>> + Send {
            let called = self.called("bootout");
            if called.is_ok() {
                let mut mac = self.mac();
                if mac.stops {
                    mac.listener = Listener::Nobody;
                    if mac.looks_to_end == 0 {
                        self.ended(&mut mac);
                    } else {
                        self.underway.lock().unwrap().ending = Some(mac.looks_to_end);
                    }
                }
            }
            std::future::ready(called)
        }

        fn listener(&self) -> impl Future<Output = Result<Listener, String>> + Send {
            if let Err(why) = self.answered("listener") {
                return std::future::ready(Err(why));
            }
            let mut underway = self.underway.lock().unwrap();
            let mut mac = self.mac();
            match underway.answering.take() {
                Some((program, 0)) => mac.listener = Listener::Program(program),
                Some((program, looks)) => underway.answering = Some((program, looks - 1)),
                None => {}
            }
            drop(underway);
            let listener = mac.listener.clone();
            drop(mac);
            std::future::ready(Ok(listener))
        }

        fn port_answers(&self) -> impl Future<Output = bool> + Send {
            std::future::ready(self.mac().another_account_listens)
        }

        fn host_name(&self) -> Option<String> {
            self.mac().host_name.map(str::to_owned)
        }
    }

    struct Home {
        _directory: tempfile::TempDir,
        places: Places,
    }

    fn home() -> Home {
        let directory = tempfile::tempdir().unwrap();
        let places = Places {
            plist: agent::plist_path(directory.path()),
            data: directory.path().join("data"),
            last_exit: directory.path().join("data/sharing-last-exit"),
            refusals: directory.path().join("data/sharing-refusals"),
            secret: directory.path().join("data/sharing-secret"),
            program: PROGRAM.into(),
            cannot_share: None,
        };
        Home {
            _directory: directory,
            places,
        }
    }

    impl Home {
        /// The Mac this home is on.
        fn host(&self) -> Host {
            Host::Mac(self.places.clone())
        }

        fn with_plist(self) -> Self {
            self.with_plist_running(Path::new(PROGRAM))
        }

        fn with_plist_running(self, program: &Path) -> Self {
            std::fs::create_dir_all(self.places.plist.parent().unwrap()).unwrap();
            std::fs::write(
                &self.places.plist,
                agent::written(program, &self.places.data),
            )
            .unwrap();
            self
        }

        fn with_secret(self) -> Self {
            secret().write(&self.places.secret).unwrap();
            self
        }

        /// What Serve maps the sharing port to behind the secret written here.
        fn mapped(&self) -> String {
            Secret::read(&self.places.secret).unwrap().target(TARGET)
        }
    }

    /// What Serve maps the sharing port to once an earlier Turn On mapped it.
    fn mapped() -> String {
        format!("{TARGET}/an-earlier-secret-0123456789abcdef")
    }

    fn secret() -> Secret {
        Secret::fresh().unwrap()
    }

    fn on() -> Mac {
        Mac {
            mapping: Some(mapped()),
            loaded: true,
            listener: Listener::Program(PROGRAM.into()),
            ..sharable()
        }
    }

    /// Waits whose looks follow one another at once, with deadlines of type `Expiry`.
    type AtOnce<Expiry> = Waits<fn() -> Ready<()>, fn(Wait) -> Expiry>;

    /// A deadline of either kind.
    type Either = Pin<Box<dyn Future<Output = ()> + Send>>;

    /// Looks that follow one another at once, with deadlines that never pass.
    fn patient() -> AtOnce<Pending<()>> {
        Waits {
            look_again: at_once,
            deadline: |_| std::future::pending(),
        }
    }

    /// Looks that follow one another at once, with deadlines already passed.
    fn hurried() -> AtOnce<Ready<()>> {
        Waits {
            look_again: at_once,
            deadline: |_| std::future::ready(()),
        }
    }

    /// Looks that follow one another at once, with the wait for a listener to
    /// answer already over and the wait for one to stop never over.
    fn hurried_to_listen() -> AtOnce<Either> {
        Waits {
            look_again: at_once,
            deadline: |wait| match wait {
                Wait::Listening => Box::pin(std::future::ready(())),
                Wait::Stopping => Box::pin(std::future::pending()),
            },
        }
    }

    /// The pause between two looks, which a test does not wait out.
    fn at_once() -> Ready<()> {
        std::future::ready(())
    }

    /// Poll `step` once, as a runtime would when it first runs it.
    fn polled<T>(step: Pin<&mut impl Future<Output = T>>) -> Poll<T> {
        step.poll(&mut Context::from_waker(Waker::noop()))
    }

    #[tokio::test]
    async fn a_mac_with_none_of_sharing_is_off_and_offers_only_turn_on() {
        let home = home();

        let state = read(&Fake::of(sharable()), &home.host()).await;

        assert_eq!(state.kind, Kind::Off);
        assert!(state.can_turn_on && !state.can_turn_off);
    }

    #[tokio::test]
    async fn turning_on_starts_the_listener_before_serve_maps_the_port_to_it() {
        let home = home();
        let fake = Fake::of(sharable());

        let state = turn_on(&fake, &home.host(), &secret(), &patient())
            .await
            .unwrap();

        assert_eq!(state.kind, Kind::On);
        assert_eq!(fake.calls(), ["bootstrap", "map"]);
        let written = std::fs::read(&home.places.plist).unwrap();
        assert_eq!(agent::program_of(&written), Some(PathBuf::from(PROGRAM)));
    }

    #[tokio::test]
    async fn turning_on_maps_the_port_to_the_listener_behind_a_secret_it_writes_first() {
        let home = home();
        let fake = Fake::of(sharable());
        let secret = secret();

        turn_on(&fake, &home.host(), &secret, &patient())
            .await
            .unwrap();

        assert_eq!(fake.mac().mapping, Some(secret.target(TARGET)));
        assert_eq!(Secret::read(&home.places.secret), Some(secret));
    }

    #[tokio::test]
    async fn turning_on_again_unmaps_the_earlier_secret_before_the_listener_reloads() {
        let home = home().with_plist();
        let fake = Fake::of(Mac {
            listener: Listener::Nobody,
            ..on()
        });
        let secret = secret();

        turn_on(&fake, &home.host(), &secret, &patient())
            .await
            .unwrap();

        assert_eq!(fake.calls(), ["unmap", "bootout", "bootstrap", "map"]);
        assert_eq!(fake.mac().mapping, Some(secret.target(TARGET)));
    }

    #[tokio::test]
    async fn turning_on_hands_the_listener_the_folder_its_secret_is_written_to() {
        let home = home();

        turn_on(&Fake::of(sharable()), &home.host(), &secret(), &patient())
            .await
            .unwrap();

        let agent: plist::Value = plist::from_file(&home.places.plist).unwrap();
        let handed = agent
            .as_dictionary()
            .and_then(|agent| agent.get("EnvironmentVariables")?.as_dictionary())
            .and_then(|environment| environment.get("TRUNK_DATA_DIR")?.as_string());
        assert_eq!(handed.map(PathBuf::from), Some(home.places.data.clone()));
    }

    #[tokio::test]
    async fn turning_on_that_cannot_stop_the_earlier_listener_keeps_its_secret() {
        let home = home().with_plist();
        let earlier = secret();
        earlier.write(&home.places.secret).unwrap();
        let fake = Fake::of(Mac {
            listener: Listener::Nobody,
            failing: &["unmap"],
            ..on()
        });

        let refused = turn_on(&fake, &home.host(), &secret(), &patient()).await;

        assert_eq!(refused.unwrap_err(), "unmap failed");
        assert_eq!(Secret::read(&home.places.secret), Some(earlier));
    }

    #[tokio::test]
    async fn turning_on_does_not_report_the_stopped_listeners_last_exit_as_the_new_ones() {
        let home = home().with_plist();
        let fake = Fake::of(Mac {
            listener: Listener::Nobody,
            looks_to_end: 1,
            looks_to_answer: 1,
            exits_with: Some("ended when told to"),
            ..on()
        })
        .writing_its_last_exit_to(&home.places.last_exit);

        let refused = turn_on(&fake, &home.host(), &secret(), &hurried_to_listen()).await;

        assert_eq!(
            refused.unwrap_err(),
            "The listener is not answering: it did not start in time"
        );
    }

    #[tokio::test]
    async fn the_wait_for_the_listener_to_answer_starts_once_launchd_has_its_job() {
        let home = home().with_plist();
        let fake = Fake::of(Mac {
            listener: Listener::Nobody,
            ..on()
        });
        let calls_when_asked = Mutex::new(Vec::new());
        let waits = Waits {
            look_again: at_once,
            deadline: |wait| {
                if wait == Wait::Listening {
                    *calls_when_asked.lock().unwrap() = fake.calls();
                }
                std::future::pending::<()>()
            },
        };

        turn_on(&fake, &home.host(), &secret(), &waits)
            .await
            .unwrap();

        assert_eq!(
            calls_when_asked.into_inner().unwrap(),
            ["unmap", "bootout", "bootstrap"]
        );
    }

    #[tokio::test]
    async fn turning_on_maps_the_port_only_once_the_listener_answers() {
        let home = home();
        let fake = Fake::of(Mac {
            looks_to_answer: 3,
            ..sharable()
        });

        turn_on(&fake, &home.host(), &secret(), &patient())
            .await
            .unwrap();

        assert_eq!(
            fake.mac().listening_when_mapped,
            Some(Listener::Program(PROGRAM.into()))
        );
    }

    #[tokio::test]
    async fn a_trunk_listener_launchd_did_not_start_blocks_sharing_and_is_named() {
        let home = home();
        let fake = Fake::of(Mac {
            listener: Listener::Program(PROGRAM.into()),
            ..sharable()
        });

        let state = read(&fake, &home.host()).await;

        assert_eq!(state.kind, Kind::BlockedBySquatter);
        assert_eq!(state.squatter.as_deref(), Some(PROGRAM));
    }

    #[tokio::test]
    async fn a_listener_running_the_program_the_plist_names_is_sharings_own() {
        let earlier = Path::new("/Applications/Old Trunk.app/Contents/MacOS/trunk");
        let home = home().with_plist_running(earlier).with_secret();
        let fake = Fake::of(Mac {
            mapping: Some(home.mapped()),
            listener: Listener::Program(earlier.into()),
            ..on()
        });

        let state = read(&fake, &home.host()).await;

        assert_eq!(state.kind, Kind::On);
    }

    #[tokio::test]
    async fn turning_off_a_listener_running_the_program_the_plist_names_keeps_its_files_until_it_ends()
     {
        let earlier = Path::new("/Applications/Old Trunk.app/Contents/MacOS/trunk");
        let home = home().with_plist_running(earlier).with_secret();
        let fake = Fake::of(Mac {
            listener: Listener::Program(earlier.into()),
            looks_to_end: 2,
            ..on()
        });

        let turned = turn_off(&fake, &home.host(), &hurried()).await;

        assert_eq!(turned.left, ["the listener, which did not stop in time"]);
        assert!(home.places.plist.exists());
        assert!(home.places.secret.exists());
    }

    #[tokio::test]
    async fn a_mapping_to_the_listener_behind_another_secret_than_its_own_is_partly_on() {
        let home = home().with_plist().with_secret();

        let state = read(&Fake::of(on()), &home.host()).await;

        assert_eq!(state.kind, Kind::PartlyOn);
        assert!(state.can_turn_on && state.can_turn_off);
    }

    #[tokio::test]
    async fn a_mapping_to_the_listener_behind_its_own_secret_is_on() {
        let home = home().with_plist().with_secret();
        let fake = Fake::of(Mac {
            mapping: Some(home.mapped()),
            ..on()
        });

        let state = read(&fake, &home.host()).await;

        assert_eq!(state.kind, Kind::On);
    }

    #[tokio::test]
    async fn a_mapping_to_another_port_that_starts_with_the_listeners_is_not_trunks() {
        let home = home();
        let fake = Fake::of(Mac {
            mapping: Some(format!("{TARGET}9")),
            ..sharable()
        });

        let state = read(&fake, &home.host()).await;

        assert_eq!(state.kind, Kind::BlockedByMapping);
    }

    #[tokio::test]
    async fn turning_on_again_reloads_the_job_so_launchd_reads_the_new_plist() {
        let home = home().with_plist_running(Path::new(
            "/Applications/Old Trunk.app/Contents/MacOS/trunk",
        ));
        let fake = Fake::of(Mac {
            loaded: true,
            ..sharable()
        });

        turn_on(&fake, &home.host(), &secret(), &patient())
            .await
            .unwrap();

        assert_eq!(fake.calls(), ["bootout", "bootstrap", "map"]);
        assert_eq!(fake.mac().listener, Listener::Program(PROGRAM.into()));
    }

    #[tokio::test]
    async fn a_mac_more_than_one_person_signs_in_to_cannot_share_and_names_them() {
        let home = home();
        let fake = Fake::of(Mac {
            accounts: vec!["ada", "eve"],
            ..sharable()
        });

        let state = read(&fake, &home.host()).await;

        assert_eq!(state.kind, Kind::Unavailable);
        assert_eq!(
            state.reasons,
            ["more than one account can sign in to this Mac: ada, eve"]
        );
        assert!(!state.can_turn_on && !state.can_turn_off);
    }

    #[tokio::test]
    async fn a_mac_that_signs_in_accounts_of_a_directory_server_cannot_share_and_names_it() {
        let home = home();
        let fake = Fake::of(Mac {
            directories: vec!["/LDAPv3/ldap.example.com"],
            ..sharable()
        });

        let state = read(&fake, &home.host()).await;

        assert_eq!(state.kind, Kind::Unavailable);
        assert_eq!(
            state.reasons,
            [
                "accounts of a directory server can sign in too, which Trunk cannot count: /LDAPv3/ldap.example.com"
            ]
        );
    }

    #[tokio::test]
    async fn turning_on_a_mac_more_than_one_person_signs_in_to_is_refused_before_anything_is_touched()
     {
        let home = home();
        let fake = Fake::of(Mac {
            accounts: vec!["ada", "eve"],
            ..sharable()
        });

        let refused = turn_on(&fake, &home.host(), &secret(), &patient()).await;

        assert!(refused.unwrap_err().contains("more than one account"));
        assert_eq!(fake.calls(), Vec::<&str>::new());
        assert!(!home.places.plist.exists());
    }

    #[tokio::test]
    async fn every_reason_a_mac_cannot_share_is_listed() {
        let mut home = home();
        home.places.cannot_share = Some("Trunk is not installed in Applications".into());
        let fake = Fake::of(Mac {
            tailscale: Ok(Status {
                login: None,
                magic_dns: false,
                https: false,
                macs: Vec::new(),
                ..connected()
            }),
            ..sharable()
        });

        let state = read(&fake, &home.host()).await;

        assert_eq!(
            state.reasons,
            [
                "this Mac is tagged in Tailscale, so it belongs to no login",
                "MagicDNS is off for this tailnet",
                "HTTPS certificates are off for this tailnet",
                "Trunk is not installed in Applications",
            ]
        );
    }

    #[tokio::test]
    async fn a_mac_whose_tailscale_cannot_say_how_it_stands_cannot_share_for_that_one_reason() {
        let home = home();
        let fake = Fake::of(Mac {
            tailscale: Err("Tailscale is not connected on this machine".into()),
            failing: &["mapping"],
            ..sharable()
        });

        let state = read(&fake, &home.host()).await;

        assert_eq!(state.kind, Kind::Unavailable);
        assert_eq!(
            state.reasons,
            ["Tailscale is not connected on this machine"]
        );
    }

    #[tokio::test]
    async fn a_mac_on_a_tailnet_is_named_by_its_name_there() {
        let home = home();

        let state = read(&Fake::of(sharable()), &home.host()).await;

        assert_eq!(
            state.machine,
            Some(Machine {
                name: "delta".into(),
            })
        );
    }

    #[tokio::test]
    async fn a_mac_whose_tailscale_cannot_say_how_it_stands_is_named_by_its_host_name() {
        let home = home();
        let fake = Fake::of(Mac {
            tailscale: Err("Tailscale is not connected on this machine".into()),
            ..sharable()
        });

        let state = read(&fake, &home.host()).await;

        assert_eq!(
            state.machine,
            Some(Machine {
                name: HOST_NAME.into(),
            })
        );
    }

    #[tokio::test]
    async fn a_mac_is_named_by_the_short_name_its_tailnet_gives_it() {
        let home = home();
        let fake = Fake::of(Mac {
            tailscale: Ok(Status {
                name: "Delta.tail1234.ts.net".into(),
                ..connected()
            }),
            ..sharable()
        });

        let state = read(&fake, &home.host()).await;

        assert_eq!(
            state.machine.map(|machine| machine.name).as_deref(),
            Some("delta")
        );
    }

    #[tokio::test]
    async fn a_mac_whose_tailnet_name_has_no_first_label_is_named_by_its_host_name() {
        let home = home();
        let fake = Fake::of(Mac {
            tailscale: Ok(Status {
                name: ".tail1234.ts.net".into(),
                ..connected()
            }),
            ..sharable()
        });

        let state = read(&fake, &home.host()).await;

        assert_eq!(
            state.machine.map(|machine| machine.name).as_deref(),
            Some(HOST_NAME)
        );
    }

    #[tokio::test]
    async fn a_mac_with_no_name_on_a_tailnet_or_its_network_names_no_machine() {
        let home = home();
        let fake = Fake::of(Mac {
            tailscale: Err("Tailscale is not connected on this machine".into()),
            host_name: None,
            ..sharable()
        });

        let state = read(&fake, &home.host()).await;

        assert_eq!(state.machine, None);
    }

    #[tokio::test]
    async fn a_mac_says_how_long_a_push_is_given_once_sharing_turns_off() {
        let home = home();

        let state = read(&Fake::of(sharable()), &home.host()).await;

        assert_eq!(state.cut_after_seconds, TIME_FOR_SESSIONS.as_secs());
    }

    #[tokio::test]
    async fn a_system_other_than_macos_names_no_machine() {
        let state = read(&Fake::of(sharable()), &Host::OtherSystem).await;

        assert_eq!(state.machine, None);
    }

    #[tokio::test]
    async fn a_system_other_than_macos_reads_as_one_where_sharing_is_not_built() {
        let state = read(&Fake::of(sharable()), &Host::OtherSystem).await;

        assert_eq!(state.kind, Kind::OtherSystem);
        assert_eq!(state.reasons, Vec::<String>::new());
        assert!(!state.can_turn_on && !state.can_turn_off);
    }

    #[tokio::test]
    async fn a_system_other_than_macos_refuses_turn_on() {
        let refused = turn_on(
            &Fake::of(sharable()),
            &Host::OtherSystem,
            &secret(),
            &patient(),
        )
        .await;

        assert_eq!(
            refused,
            Err("Sharing cannot be turned on: sharing is available on macOS".to_owned())
        );
    }

    #[tokio::test]
    async fn a_mac_whose_launchd_cannot_say_whether_the_job_is_loaded_cannot_share_and_says_why() {
        let home = home();
        let fake = Fake::of(Mac {
            failing: &["loaded"],
            ..sharable()
        });

        let state = read(&fake, &home.host()).await;

        assert_eq!(state.kind, Kind::Unavailable);
        assert_eq!(state.reasons, ["loaded failed"]);
    }

    #[tokio::test]
    async fn a_mac_whose_accounts_cannot_be_listed_cannot_share_and_says_why() {
        let home = home();
        let fake = Fake::of(Mac {
            failing: &["accounts"],
            ..sharable()
        });

        let state = read(&fake, &home.host()).await;

        assert_eq!(state.kind, Kind::Unavailable);
        assert_eq!(state.reasons, ["accounts failed"]);
    }

    #[tokio::test]
    async fn a_mac_whose_launchd_cannot_say_what_login_items_turned_off_cannot_share_and_says_why()
    {
        let home = home();
        let fake = Fake::of(Mac {
            failing: &["disabled"],
            ..sharable()
        });

        let state = read(&fake, &home.host()).await;

        assert_eq!(state.kind, Kind::Unavailable);
        assert_eq!(state.reasons, ["disabled failed"]);
    }

    #[tokio::test]
    async fn a_mac_whose_serve_mapping_cannot_be_read_cannot_share_and_says_why() {
        let home = home();
        let fake = Fake::of(Mac {
            failing: &["mapping"],
            ..sharable()
        });

        let state = read(&fake, &home.host()).await;

        assert_eq!(state.kind, Kind::Unavailable);
        assert_eq!(state.reasons, ["mapping failed"]);
    }

    #[tokio::test]
    async fn a_look_at_the_listeners_port_that_fails_is_a_reason_and_names_no_squatter() {
        let home = home();
        let fake = Fake::of(Mac {
            failing: &["listener"],
            another_account_listens: true,
            ..sharable()
        });

        let state = read(&fake, &home.host()).await;

        assert_eq!(state.kind, Kind::Unavailable);
        assert_eq!(state.reasons, ["listener failed"]);
        assert_eq!(state.squatter, None);
    }

    #[tokio::test]
    async fn a_process_of_another_account_on_the_listeners_port_blocks_sharing() {
        let home = home();
        let fake = Fake::of(Mac {
            another_account_listens: true,
            ..sharable()
        });

        let state = read(&fake, &home.host()).await;

        assert_eq!(state.kind, Kind::BlockedBySquatter);
        assert_eq!(
            state.squatter.as_deref(),
            Some("a process of another account")
        );
    }

    #[tokio::test]
    async fn a_mac_that_became_unavailable_while_sharing_still_offers_turn_off() {
        let home = home().with_plist();
        let fake = Fake::of(Mac {
            accounts: vec!["ada", "eve"],
            ..on()
        });

        let state = read(&fake, &home.host()).await;

        assert_eq!(state.kind, Kind::Unavailable);
        assert!(!state.can_turn_on && state.can_turn_off);
    }

    #[tokio::test]
    async fn a_port_mapped_elsewhere_blocks_sharing_and_is_named() {
        let home = home();
        let elsewhere = "http://127.0.0.1:3773";
        let fake = Fake::of(Mac {
            mapping: Some(elsewhere.into()),
            ..sharable()
        });

        let state = read(&fake, &home.host()).await;

        assert_eq!(state.kind, Kind::BlockedByMapping);
        assert_eq!(state.mapping.as_deref(), Some(elsewhere));
        assert!(!state.can_turn_on);
    }

    #[tokio::test]
    async fn turning_off_leaves_a_mapping_of_the_port_it_did_not_add() {
        let home = home();
        let elsewhere = "http://127.0.0.1:3773";
        let fake = Fake::of(Mac {
            mapping: Some(elsewhere.into()),
            ..sharable()
        });

        turn_off(&fake, &home.host(), &patient()).await;

        assert_eq!(fake.mac().mapping.as_deref(), Some(elsewhere));
        assert_eq!(fake.calls(), Vec::<&str>::new());
    }

    #[tokio::test]
    async fn another_program_on_the_listeners_port_blocks_sharing() {
        let home = home();
        let fake = Fake::of(Mac {
            listener: Listener::Program("/usr/bin/nc".into()),
            ..sharable()
        });

        let state = read(&fake, &home.host()).await;

        assert_eq!(state.kind, Kind::BlockedBySquatter);
        assert_eq!(state.squatter.as_deref(), Some("/usr/bin/nc"));
        assert!(!state.can_turn_on);
    }

    #[tokio::test]
    async fn a_listener_turned_off_in_login_items_is_not_turned_back_on() {
        let home = home().with_plist();
        let fake = Fake::of(Mac {
            disabled: true,
            mapping: Some(mapped()),
            ..sharable()
        });

        let state = read(&fake, &home.host()).await;

        assert_eq!(state.kind, Kind::TurnedOffInLoginItems);
        assert!(!state.can_turn_on && state.can_turn_off);
    }

    #[tokio::test]
    async fn sharing_on_with_no_listener_says_why_it_stopped() {
        let home = home().with_plist().with_secret();
        last_exit::write(&home.places.last_exit, "Trunk could not read its accounts").unwrap();
        let fake = Fake::of(Mac {
            mapping: Some(home.mapped()),
            listener: Listener::Nobody,
            loaded: false,
            ..on()
        });

        let state = read(&fake, &home.host()).await;

        assert_eq!(state.kind, Kind::OnNotAnswering);
        assert_eq!(
            state.stopped.as_deref(),
            Some("Trunk could not read its accounts")
        );
        assert!(state.can_turn_on && state.can_turn_off);
    }

    #[tokio::test]
    async fn sharing_on_with_no_listener_and_no_last_exit_says_it_stopped() {
        let home = home().with_plist().with_secret();
        let fake = Fake::of(Mac {
            mapping: Some(home.mapped()),
            listener: Listener::Nobody,
            ..on()
        });

        let state = read(&fake, &home.host()).await;

        assert_eq!(state.stopped.as_deref(), Some("the listener stopped"));
    }

    #[tokio::test]
    async fn a_plist_alone_is_partly_on() {
        let home = home().with_plist();

        let state = read(&Fake::of(sharable()), &home.host()).await;

        assert_eq!(state.kind, Kind::PartlyOn);
        assert!(state.can_turn_on && state.can_turn_off);
    }

    #[tokio::test]
    async fn turning_off_removes_the_mapping_before_stopping_the_listener_and_then_its_files() {
        let home = home().with_plist();
        last_exit::write(&home.places.last_exit, "ended when told to").unwrap();
        std::fs::write(&home.places.refusals, "0 it was no WebSocket upgrade\n").unwrap();
        secret().write(&home.places.secret).unwrap();
        let fake = Fake::of(on());

        let turned = turn_off(&fake, &home.host(), &patient()).await;

        assert_eq!(fake.calls(), ["unmap", "bootout"]);
        assert_eq!(turned.state.kind, Kind::Off);
        assert!(turned.left.is_empty(), "{:?}", turned.left);
        assert!(!home.places.plist.exists());
        assert!(!home.places.last_exit.exists());
        assert!(!home.places.refusals.exists());
        assert!(!home.places.secret.exists());
    }

    #[tokio::test]
    async fn a_listener_that_does_not_stop_leaves_its_plist_and_says_so() {
        let home = home().with_plist();
        let fake = Fake::of(Mac {
            stops: false,
            ..on()
        });

        let turned = turn_off(&fake, &home.host(), &hurried()).await;

        assert_eq!(turned.left, ["the listener, which did not stop in time"]);
        assert!(home.places.plist.exists());
        assert!(turned.state.can_turn_off);
    }

    #[tokio::test]
    async fn a_listener_that_does_not_start_in_time_is_reported_with_its_last_exit() {
        let home = home();
        let fake = Fake::of(Mac {
            starts: false,
            exits_with: Some("this Mac does not share"),
            ..sharable()
        })
        .writing_its_last_exit_to(&home.places.last_exit);

        let refused = turn_on(&fake, &home.host(), &secret(), &hurried()).await;

        assert_eq!(
            refused.unwrap_err(),
            "The listener is not answering: this Mac does not share"
        );
        assert_eq!(fake.calls(), ["bootstrap"]);
    }

    #[tokio::test]
    async fn a_mapping_tailscale_did_not_make_is_reported() {
        let home = home();
        let fake = Fake::of(Mac {
            maps: false,
            ..sharable()
        });

        let refused = turn_on(&fake, &home.host(), &secret(), &patient()).await;

        assert!(refused.unwrap_err().contains("HTTPS"));
    }

    #[tokio::test]
    async fn a_mapping_tailscale_refused_is_reported_with_what_it_said() {
        let home = home();
        let fake = Fake::of(Mac {
            failing: &["map"],
            ..sharable()
        });

        let refused = turn_on(&fake, &home.host(), &secret(), &patient()).await;

        assert_eq!(refused.unwrap_err(), "map failed");
    }

    #[tokio::test]
    async fn turning_on_does_not_report_a_last_exit_from_an_earlier_run() {
        let home = home();
        last_exit::write(&home.places.last_exit, "ended when told to").unwrap();
        let fake = Fake::of(Mac {
            starts: false,
            ..sharable()
        });

        let refused = turn_on(&fake, &home.host(), &secret(), &hurried()).await;

        assert_eq!(
            refused.unwrap_err(),
            "The listener is not answering: it did not start in time"
        );
    }

    #[tokio::test]
    async fn turning_off_removes_the_listeners_files_only_once_its_process_has_ended() {
        let home = home().with_plist();
        secret().write(&home.places.secret).unwrap();
        let fake = Fake::of(Mac {
            looks_to_end: 2,
            exits_with: Some("ended when told to"),
            ..on()
        })
        .writing_its_last_exit_to(&home.places.last_exit);

        let turned = turn_off(&fake, &home.host(), &patient()).await;

        assert_eq!(turned.state.kind, Kind::Off);
        assert!(turned.left.is_empty(), "{:?}", turned.left);
        assert!(!home.places.last_exit.exists());
        assert!(!home.places.secret.exists());
    }

    #[tokio::test]
    async fn turning_off_with_no_job_loaded_removes_the_files_and_leaves_a_listener_it_did_not_start()
     {
        let home = home().with_plist().with_secret();
        let fake = Fake::of(Mac {
            loaded: false,
            listener: Listener::Program(PROGRAM.into()),
            mapping: Some(home.mapped()),
            ..sharable()
        });

        let turned = turn_off(&fake, &home.host(), &hurried()).await;

        assert!(turned.left.is_empty(), "{:?}", turned.left);
        assert!(!home.places.plist.exists());
        assert_eq!(turned.state.kind, Kind::BlockedBySquatter);
    }

    #[tokio::test]
    async fn turning_off_that_cannot_tell_whether_the_job_runs_says_so_once_and_keeps_the_files() {
        let home = home().with_plist().with_secret();
        let fake = Fake::of(Mac {
            failing: &["loaded"],
            ..on()
        });

        let turned = turn_off(&fake, &home.host(), &hurried()).await;

        assert_eq!(turned.left, ["the listener's job: loaded failed"]);
        assert!(home.places.plist.exists());
        assert!(home.places.secret.exists());
    }

    #[tokio::test]
    async fn turning_off_goes_on_when_the_mapping_cannot_be_removed() {
        let home = home().with_plist();
        let fake = Fake::of(Mac {
            failing: &["unmap"],
            ..on()
        });

        let turned = turn_off(&fake, &home.host(), &patient()).await;

        assert_eq!(fake.calls(), ["unmap", "bootout"]);
        assert_eq!(turned.left, ["the Serve mapping: unmap failed"]);
        assert!(!home.places.plist.exists());
        assert!(!home.places.secret.exists());
    }

    #[test]
    fn a_step_asked_for_while_another_runs_starts_once_that_one_ends() {
        let (end_first, first_ends) = tokio::sync::oneshot::channel::<()>();
        let mut first = std::pin::pin!(one_at_a_time(async {
            first_ends.await.unwrap();
        }));
        let mut second = std::pin::pin!(one_at_a_time(async {}));

        let first_runs = polled(first.as_mut());
        let second_waits = polled(second.as_mut());
        end_first.send(()).unwrap();

        assert!(first_runs.is_pending());
        assert!(second_waits.is_pending());
        assert!(polled(first.as_mut()).is_ready());
        assert!(polled(second.as_mut()).is_ready());
    }
}
