//! How sharing stands on this Mac, and the steps that turn it on and off.
//!
//! Each piece sharing is made of is read, and each step taken, through `System`,
//! which the app runs against the Mac and a test runs against a fake.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;

use super::agent::{self, TARGET};
use crate::serve::accounts::Account;
use crate::serve::last_exit;
use crate::serve::secret::{self, Secret};
use crate::tailscale::Status;

/// How often a step that waits on the listener looks again.
const LOOK_AGAIN: Duration = Duration::from_millis(100);

/// Which process listens on the listener's port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Listener {
    Nobody,
    /// A process of this account running the program at the path.
    Program(PathBuf),
    /// Something this account cannot see, described as far as it can be.
    Unseen(String),
}

/// What the Mac tells about each piece of sharing, and what changes them.
pub(crate) trait System: Sync {
    /// How this machine stands on its tailnet.
    fn tailscale(&self) -> impl Future<Output = Result<Status, String>> + Send;
    /// The accounts that count against sharing.
    fn accounts(&self) -> impl Future<Output = Result<Vec<Account>, String>> + Send;
    /// What Serve maps the sharing port to, if anything.
    fn mapping(&self) -> impl Future<Output = Result<Option<String>, String>> + Send;
    /// Map the sharing port to `target`.
    fn map(&self, target: &str) -> impl Future<Output = Result<(), String>> + Send;
    /// Remove the sharing port's mapping, and no other.
    fn unmap(&self) -> impl Future<Output = Result<(), String>> + Send;
    /// Whether launchd has the listener's job loaded.
    fn loaded(&self) -> impl Future<Output = Result<bool, String>> + Send;
    /// Whether the user turned the job off in Login Items.
    fn disabled(&self) -> impl Future<Output = Result<bool, String>> + Send;
    /// Load the job the plist at `plist` describes.
    fn bootstrap(&self, plist: &Path) -> impl Future<Output = Result<(), String>> + Send;
    /// Unload the job, which stops the listener.
    fn bootout(&self) -> impl Future<Output = Result<(), String>> + Send;
    /// Which process listens on the listener's port.
    fn listener(&self) -> impl Future<Output = Listener> + Send;
}

/// Where sharing keeps its files, and the Trunk that would share.
#[derive(Debug, Clone)]
pub struct Places {
    pub plist: PathBuf,
    pub last_exit: PathBuf,
    /// The secret the listener admits requests by.
    pub secret: PathBuf,
    /// This Trunk's program, which the plist names when it turns sharing on.
    pub program: PathBuf,
    /// Why this Trunk may not share, from where it is installed and which build it
    /// is, if it may not.
    pub not_installed: Option<String>,
    /// Whether this is macOS, the only system that shares.
    pub macos: bool,
}

/// How sharing stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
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

/// How sharing stands, with everything the Sharing section shows of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub kind: Kind,
    /// Why this Mac cannot share, each one.
    pub reasons: Vec<String>,
    /// Every account that counts, when more than one does.
    pub accounts: Vec<String>,
    /// What the sharing port maps to, when it blocks sharing.
    pub mapping: Option<String>,
    /// What holds the listener's port, when it blocks sharing.
    pub squatter: Option<String>,
    /// Why the listener stopped, when sharing is on and nothing answers.
    pub stopped: Option<String>,
    pub can_turn_on: bool,
    pub can_turn_off: bool,
}

/// Read how sharing stands on `system`, with its files at `places`.
pub(crate) async fn read(system: &impl System, places: &Places) -> State {
    let mut reasons = Vec::new();
    let mut accounts = Vec::new();
    if !places.macos {
        reasons.push("Sharing is available on macOS".to_owned());
    }
    match system.tailscale().await {
        Err(why) => reasons.push(why),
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
    match system.accounts().await {
        Err(why) => reasons.push(why),
        Ok(counted) if counted.len() > 1 => {
            reasons.push("more than one account can sign in to this Mac".to_owned());
            accounts = counted.into_iter().map(|account| account.name).collect();
        }
        Ok(_) => {}
    }
    if let Some(why) = &places.not_installed {
        reasons.push(why.clone());
    }

    let plist = std::fs::read(&places.plist).ok();
    let named = plist.as_deref().and_then(agent::program_of);
    let mapping = system.mapping().await.unwrap_or_else(|why| {
        reasons.push(why);
        None
    });
    let loaded = system.loaded().await.unwrap_or(false);
    let disabled = system.disabled().await.unwrap_or(false);
    let listener = system.listener().await;
    let trunks_listener = match &listener {
        Listener::Program(program) => program == &places.program || named.as_ref() == Some(program),
        _ => false,
    };
    let squatter = match &listener {
        Listener::Program(program) if !trunks_listener => Some(program.display().to_string()),
        Listener::Unseen(what) => Some(what.clone()),
        _ => None,
    };
    let trunks_mapping = mapping.as_deref().is_some_and(agent::is_the_listener);
    let pieces = [plist.is_some(), loaded, trunks_listener, trunks_mapping];

    let kind = if !reasons.is_empty() {
        Kind::Unavailable
    } else if mapping.is_some() && !trunks_mapping {
        Kind::BlockedByMapping
    } else if squatter.is_some() {
        Kind::BlockedBySquatter
    } else if disabled {
        Kind::TurnedOffInLoginItems
    } else if pieces.iter().all(|piece| !piece) {
        Kind::Off
    } else if pieces.iter().all(|piece| *piece) {
        Kind::On
    } else if plist.is_some() && trunks_mapping && !trunks_listener {
        Kind::OnNotAnswering
    } else {
        Kind::PartlyOn
    };
    let stopped = (kind == Kind::OnNotAnswering).then(|| {
        last_exit::read(&places.last_exit)
            .map_or_else(|| "the listener stopped".to_owned(), |last| last.reason)
    });

    State {
        kind,
        reasons,
        accounts,
        mapping: mapping.filter(|_| kind == Kind::BlockedByMapping),
        squatter: squatter.filter(|_| kind == Kind::BlockedBySquatter),
        stopped,
        can_turn_on: matches!(kind, Kind::Off | Kind::OnNotAnswering | Kind::PartlyOn),
        can_turn_off: pieces.iter().any(|piece| *piece),
    }
}

/// Turn sharing on: the listener first, so the mapping never points at nothing,
/// admitting only requests whose path starts with `secret`, and then the mapping
/// behind it. `listening_expired` bounds the wait for the listener to answer and
/// `mapping_expired` the call that maps the port.
///
/// # Errors
///
/// Returns why in words a user is shown, with sharing left as far as it got, which
/// Turn Off cleans up.
pub(crate) async fn turn_on(
    system: &impl System,
    places: &Places,
    secret: &Secret,
    listening_expired: impl Future<Output = ()> + Send,
    mapping_expired: impl Future<Output = ()> + Send,
) -> Result<State, String> {
    let before = read(system, places).await;
    if !before.can_turn_on {
        return Err(format!("Sharing cannot be turned on: {}", refusal(&before)));
    }

    secret
        .write(&places.secret)
        .map_err(|error| format!("The listener's secret could not be written: {error}"))?;
    if let Some(folder) = places.plist.parent() {
        std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    }
    std::fs::write(&places.plist, agent::written(&places.program))
        .map_err(|error| format!("The launch agent could not be written: {error}"))?;
    if system
        .mapping()
        .await?
        .is_some_and(|mapped| agent::is_the_listener(&mapped))
    {
        system.unmap().await?;
    }
    if system.loaded().await? {
        system.bootout().await?;
    }
    system.bootstrap(&places.plist).await?;
    let listening = Listener::Program(places.program.clone());
    if !until(system, |listener| *listener == listening, listening_expired).await {
        let why = last_exit::read(&places.last_exit)
            .map_or_else(|| "it did not start in time".to_owned(), |last| last.reason);
        return Err(format!("The listener is not answering: {why}"));
    }

    let target = secret.target(TARGET);
    tokio::select! {
        biased;
        () = mapping_expired => return Err("Tailscale did not answer in time".to_owned()),
        mapped = system.map(&target) => mapped?,
    }
    if system.mapping().await? != Some(target) {
        return Err(
            "Tailscale did not map the port, so check that HTTPS is on for this tailnet in its admin console"
                .to_owned(),
        );
    }

    Ok(read(system, places).await)
}

/// What Turn Off did, and each piece it could not remove.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnedOff {
    pub state: State,
    pub left: Vec<String>,
}

/// Turn sharing off: the mapping first, so no viewer reaches a listener being
/// stopped. Each piece is removed when it is there, whatever happened to the others.
/// `stopping_expired` bounds the wait for the listener to stop.
pub(crate) async fn turn_off(
    system: &impl System,
    places: &Places,
    stopping_expired: impl Future<Output = ()> + Send,
) -> TurnedOff {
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
    match system.loaded().await {
        Ok(true) => {
            if let Err(why) = system.bootout().await {
                left.push(format!("the listener's job: {why}"));
            }
        }
        Ok(false) => {}
        Err(why) => left.push(format!("the listener's job: {why}")),
    }
    let named = std::fs::read(&places.plist)
        .ok()
        .and_then(|plist| agent::program_of(&plist));
    let is_trunks = |listener: &Listener| match listener {
        Listener::Program(program) => program == &places.program || named.as_ref() == Some(program),
        _ => false,
    };
    if until(system, |listener| !is_trunks(listener), stopping_expired).await {
        for (piece, path) in [
            ("the launch agent", &places.plist),
            ("the listener's last exit", &places.last_exit),
            ("the listener's secret", &places.secret),
        ] {
            if let Err(error) = secret::remove(path) {
                left.push(format!("{piece}: {error}"));
            }
        }
    } else {
        left.push("the listener, which did not stop in time".to_owned());
    }

    TurnedOff {
        state: read(system, places).await,
        left,
    }
}

/// Whether the listener `system` names comes to satisfy `wanted` before `expired`.
async fn until(
    system: &impl System,
    wanted: impl Fn(&Listener) -> bool + Send + Sync,
    expired: impl Future<Output = ()> + Send,
) -> bool {
    tokio::pin!(expired);
    loop {
        let listener = system.listener().await;
        if wanted(&listener) {
            return true;
        }
        tokio::select! {
            biased;
            () = &mut expired => return false,
            () = tokio::time::sleep(LOOK_AGAIN) => {}
        }
    }
}

/// Why `state` offers no Turn On, in words a user is shown.
fn refusal(state: &State) -> String {
    match state.kind {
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
    use std::sync::Mutex;

    use super::*;

    const PROGRAM: &str = "/Applications/Trunk.app/Contents/MacOS/trunk";

    /// A Mac as the fake shows it, and what its launchd and Serve do when asked.
    #[derive(Clone)]
    struct Mac {
        tailscale: Result<Status, String>,
        accounts: Vec<&'static str>,
        mapping: Option<String>,
        loaded: bool,
        disabled: bool,
        listener: Listener,
        /// Whether loading the job starts the listener.
        starts: bool,
        /// Whether unloading the job stops it.
        stops: bool,
        /// Whether `tailscale serve` maps the port when asked.
        maps: bool,
    }

    fn sharable() -> Mac {
        Mac {
            tailscale: Ok(Status {
                login: Some("ada@example.com".into()),
                name: "delta.tail1234.ts.net".into(),
                suffix: "tail1234.ts.net".into(),
                machines: HashMap::new(),
                addresses: Vec::new(),
                magic_dns: true,
                https: true,
            }),
            accounts: vec!["ada"],
            mapping: None,
            loaded: false,
            disabled: false,
            listener: Listener::Nobody,
            starts: true,
            stops: true,
            maps: true,
        }
    }

    struct Fake {
        mac: Mutex<Mac>,
        calls: Mutex<Vec<&'static str>>,
    }

    impl Fake {
        fn of(mac: Mac) -> Self {
            Self {
                mac: Mutex::new(mac),
                calls: Mutex::new(Vec::new()),
            }
        }

        fn mac(&self) -> std::sync::MutexGuard<'_, Mac> {
            self.mac.lock().unwrap()
        }

        fn called(&self, call: &'static str) {
            self.calls.lock().unwrap().push(call);
        }

        fn calls(&self) -> Vec<&'static str> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl System for Fake {
        fn tailscale(&self) -> impl Future<Output = Result<Status, String>> + Send {
            std::future::ready(self.mac().tailscale.clone())
        }

        fn accounts(&self) -> impl Future<Output = Result<Vec<Account>, String>> + Send {
            let accounts = self.mac().accounts.clone();
            let accounts = accounts
                .iter()
                .map(|name| Account {
                    name: (*name).to_owned(),
                    uid: Some(501),
                })
                .collect();
            std::future::ready(Ok(accounts))
        }

        fn mapping(&self) -> impl Future<Output = Result<Option<String>, String>> + Send {
            std::future::ready(Ok(self.mac().mapping.clone()))
        }

        fn map(&self, target: &str) -> impl Future<Output = Result<(), String>> + Send {
            self.called("map");
            {
                let mut mac = self.mac();
                if mac.maps {
                    mac.mapping = Some(target.to_owned());
                }
            }
            std::future::ready(Ok(()))
        }

        fn unmap(&self) -> impl Future<Output = Result<(), String>> + Send {
            self.called("unmap");
            self.mac().mapping = None;
            std::future::ready(Ok(()))
        }

        fn loaded(&self) -> impl Future<Output = Result<bool, String>> + Send {
            std::future::ready(Ok(self.mac().loaded))
        }

        fn disabled(&self) -> impl Future<Output = Result<bool, String>> + Send {
            std::future::ready(Ok(self.mac().disabled))
        }

        fn bootstrap(&self, plist: &Path) -> impl Future<Output = Result<(), String>> + Send {
            self.called("bootstrap");
            let program = agent::program_of(&std::fs::read(plist).unwrap()).unwrap();
            {
                let mut mac = self.mac();
                mac.loaded = true;
                if mac.starts {
                    mac.listener = Listener::Program(program);
                }
            }
            std::future::ready(Ok(()))
        }

        fn bootout(&self) -> impl Future<Output = Result<(), String>> + Send {
            self.called("bootout");
            {
                let mut mac = self.mac();
                mac.loaded = false;
                if mac.stops {
                    mac.listener = Listener::Nobody;
                }
            }
            std::future::ready(Ok(()))
        }

        fn listener(&self) -> impl Future<Output = Listener> + Send {
            std::future::ready(self.mac().listener.clone())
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
            last_exit: directory.path().join("data/sharing-last-exit"),
            secret: directory.path().join("data/sharing-secret"),
            program: PROGRAM.into(),
            not_installed: None,
            macos: true,
        };
        Home {
            _directory: directory,
            places,
        }
    }

    impl Home {
        fn with_plist(self) -> Self {
            std::fs::create_dir_all(self.places.plist.parent().unwrap()).unwrap();
            std::fs::write(&self.places.plist, agent::written(Path::new(PROGRAM))).unwrap();
            self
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

    fn never() -> std::future::Pending<()> {
        std::future::pending()
    }

    fn already() -> std::future::Ready<()> {
        std::future::ready(())
    }

    #[tokio::test]
    async fn a_mac_with_none_of_sharing_is_off_and_offers_only_turn_on() {
        let home = home();

        let state = read(&Fake::of(sharable()), &home.places).await;

        assert_eq!(state.kind, Kind::Off);
        assert!(state.can_turn_on && !state.can_turn_off);
    }

    #[tokio::test]
    async fn turning_on_starts_the_listener_before_serve_maps_the_port_to_it() {
        let home = home();
        let fake = Fake::of(sharable());

        let state = turn_on(&fake, &home.places, &secret(), never(), never())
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

        turn_on(&fake, &home.places, &secret, never(), never())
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

        turn_on(&fake, &home.places, &secret, never(), never())
            .await
            .unwrap();

        assert_eq!(fake.calls(), ["unmap", "bootout", "bootstrap", "map"]);
        assert_eq!(fake.mac().mapping, Some(secret.target(TARGET)));
    }

    #[tokio::test]
    async fn a_mapping_to_the_listener_behind_any_secret_is_trunks() {
        let home = home().with_plist();

        let state = read(&Fake::of(on()), &home.places).await;

        assert_eq!(state.kind, Kind::On);
    }

    #[tokio::test]
    async fn a_mapping_to_another_port_that_starts_with_the_listeners_is_not_trunks() {
        let home = home();
        let fake = Fake::of(Mac {
            mapping: Some(format!("{TARGET}9")),
            ..sharable()
        });

        let state = read(&fake, &home.places).await;

        assert_eq!(state.kind, Kind::BlockedByMapping);
    }

    #[tokio::test]
    async fn turning_on_again_reloads_the_job_so_launchd_reads_the_new_plist() {
        let home = home().with_plist();
        let fake = Fake::of(Mac {
            loaded: true,
            ..sharable()
        });

        turn_on(&fake, &home.places, &secret(), never(), never())
            .await
            .unwrap();

        assert_eq!(fake.calls(), ["bootout", "bootstrap", "map"]);
    }

    #[tokio::test]
    async fn a_mac_more_than_one_person_signs_in_to_cannot_share_and_names_them() {
        let home = home();
        let fake = Fake::of(Mac {
            accounts: vec!["ada", "eve"],
            ..sharable()
        });

        let state = read(&fake, &home.places).await;
        let refused = turn_on(&fake, &home.places, &secret(), never(), never()).await;

        assert_eq!(state.kind, Kind::Unavailable);
        assert_eq!(state.accounts, ["ada", "eve"]);
        assert!(!state.can_turn_on && !state.can_turn_off);
        assert!(refused.unwrap_err().contains("more than one account"));
        assert_eq!(fake.calls(), Vec::<&str>::new());
        assert!(!home.places.plist.exists());
    }

    #[tokio::test]
    async fn every_reason_a_mac_cannot_share_is_listed() {
        let mut home = home();
        home.places.macos = false;
        home.places.not_installed = Some("Trunk is not installed in Applications".into());
        let mut mac = sharable();
        if let Ok(status) = &mut mac.tailscale {
            status.login = None;
            status.magic_dns = false;
            status.https = false;
        }

        let state = read(&Fake::of(mac), &home.places).await;

        assert_eq!(
            state.reasons,
            [
                "Sharing is available on macOS",
                "this Mac is tagged in Tailscale, so it belongs to no login",
                "MagicDNS is off for this tailnet",
                "HTTPS certificates are off for this tailnet",
                "Trunk is not installed in Applications",
            ]
        );
    }

    #[tokio::test]
    async fn a_mac_whose_tailscale_cannot_say_how_it_stands_cannot_share() {
        let home = home();
        let fake = Fake::of(Mac {
            tailscale: Err("Tailscale is not connected on this machine".into()),
            ..sharable()
        });

        let state = read(&fake, &home.places).await;

        assert_eq!(state.kind, Kind::Unavailable);
        assert_eq!(
            state.reasons,
            ["Tailscale is not connected on this machine"]
        );
    }

    #[tokio::test]
    async fn a_mac_that_became_unavailable_while_sharing_still_offers_turn_off() {
        let home = home().with_plist();
        let fake = Fake::of(Mac {
            accounts: vec!["ada", "eve"],
            ..on()
        });

        let state = read(&fake, &home.places).await;

        assert_eq!(state.kind, Kind::Unavailable);
        assert!(!state.can_turn_on && state.can_turn_off);
    }

    #[tokio::test]
    async fn a_port_mapped_elsewhere_blocks_sharing_and_turning_off_leaves_it() {
        let home = home();
        let elsewhere = "http://127.0.0.1:3773";
        let fake = Fake::of(Mac {
            mapping: Some(elsewhere.into()),
            ..sharable()
        });

        let state = read(&fake, &home.places).await;
        turn_off(&fake, &home.places, never()).await;

        assert_eq!(state.kind, Kind::BlockedByMapping);
        assert_eq!(state.mapping.as_deref(), Some(elsewhere));
        assert!(!state.can_turn_on);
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

        let state = read(&fake, &home.places).await;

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

        let state = read(&fake, &home.places).await;

        assert_eq!(state.kind, Kind::TurnedOffInLoginItems);
        assert!(!state.can_turn_on && state.can_turn_off);
    }

    #[tokio::test]
    async fn sharing_on_with_no_listener_says_why_it_stopped() {
        let home = home().with_plist();
        last_exit::write(&home.places.last_exit, "Trunk could not read its accounts").unwrap();
        let fake = Fake::of(Mac {
            listener: Listener::Nobody,
            loaded: false,
            ..on()
        });

        let state = read(&fake, &home.places).await;

        assert_eq!(state.kind, Kind::OnNotAnswering);
        assert_eq!(
            state.stopped.as_deref(),
            Some("Trunk could not read its accounts")
        );
        assert!(state.can_turn_on && state.can_turn_off);
    }

    #[tokio::test]
    async fn sharing_on_with_no_listener_and_no_last_exit_says_it_stopped() {
        let home = home().with_plist();
        let fake = Fake::of(Mac {
            listener: Listener::Nobody,
            ..on()
        });

        let state = read(&fake, &home.places).await;

        assert_eq!(state.stopped.as_deref(), Some("the listener stopped"));
    }

    #[tokio::test]
    async fn a_plist_alone_is_partly_on() {
        let home = home().with_plist();

        let state = read(&Fake::of(sharable()), &home.places).await;

        assert_eq!(state.kind, Kind::PartlyOn);
        assert!(state.can_turn_on && state.can_turn_off);
    }

    #[tokio::test]
    async fn turning_off_removes_the_mapping_before_stopping_the_listener_and_then_its_files() {
        let home = home().with_plist();
        last_exit::write(&home.places.last_exit, "ended when told to").unwrap();
        secret().write(&home.places.secret).unwrap();
        let fake = Fake::of(on());

        let turned = turn_off(&fake, &home.places, never()).await;

        assert_eq!(fake.calls(), ["unmap", "bootout"]);
        assert_eq!(turned.state.kind, Kind::Off);
        assert!(turned.left.is_empty(), "{:?}", turned.left);
        assert!(!home.places.plist.exists());
        assert!(!home.places.last_exit.exists());
        assert!(!home.places.secret.exists());
    }

    #[tokio::test]
    async fn a_listener_that_does_not_stop_leaves_its_plist_and_says_so() {
        let home = home().with_plist();
        let fake = Fake::of(Mac {
            stops: false,
            ..on()
        });

        let turned = turn_off(&fake, &home.places, already()).await;

        assert_eq!(turned.left, ["the listener, which did not stop in time"]);
        assert!(home.places.plist.exists());
        assert!(turned.state.can_turn_off);
    }

    #[tokio::test]
    async fn a_listener_that_does_not_start_in_time_is_reported_with_its_last_exit() {
        let home = home();
        last_exit::write(&home.places.last_exit, "this Mac does not share").unwrap();
        let fake = Fake::of(Mac {
            starts: false,
            ..sharable()
        });

        let refused = turn_on(&fake, &home.places, &secret(), already(), never()).await;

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

        let refused = turn_on(&fake, &home.places, &secret(), never(), never()).await;

        assert!(refused.unwrap_err().contains("HTTPS"));
    }

    #[tokio::test]
    async fn a_tailscale_that_does_not_map_in_time_is_reported() {
        let home = home();
        let fake = Fake::of(sharable());

        let refused = turn_on(&fake, &home.places, &secret(), never(), already()).await;

        assert_eq!(refused.unwrap_err(), "Tailscale did not answer in time");
    }
}
