//! A Mac as a test sets it up, and a home whose sharing files are its own.

use std::collections::HashMap;
use std::future::{Future, Pending, Ready};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Mutex;

use tokio::sync::Barrier;
use trunk_git::error::{Code, TrunkError};

use super::agent::{self, TARGET};
use super::host::{Host, Places};
use super::system::{Listener, System};
use super::waits::{Wait, Waits};
use crate::serve::accounts::{Account, SignIns};
use crate::serve::last_exit;
use crate::serve::secret::Secret;
use crate::tailscale::Status;

pub(super) const PROGRAM: &str = "/Applications/Trunk.app/Contents/MacOS/trunk";
/// This Mac's name on its local network, as the fake tells it.
pub(super) const HOST_NAME: &str = "ada-studio";

/// A Mac as the fake shows it, and what its launchd and Serve do when asked.
#[derive(Clone)]
pub(super) struct Mac {
    pub(super) tailscale: Result<Status, TrunkError>,
    /// Its name on its local network, when the kernel gives one.
    pub(super) host_name: Option<&'static str>,
    pub(super) accounts: Vec<&'static str>,
    /// The node of each directory server it also signs accounts in from.
    pub(super) directories: Vec<&'static str>,
    pub(super) mapping: Option<String>,
    pub(super) loaded: bool,
    pub(super) disabled: bool,
    pub(super) listener: Listener,
    /// Whether a process of another account, which no look at the listener
    /// sees, accepts connections on its port.
    pub(super) another_account_listens: bool,
    /// Whether loading the job starts the listener.
    pub(super) starts: bool,
    /// Whether unloading the job stops it.
    pub(super) stops: bool,
    /// Whether `tailscale serve` maps the port when asked.
    pub(super) maps: bool,
    /// How many looks at the listener, once the job is loaded, find it not yet
    /// answering.
    pub(super) looks_to_answer: usize,
    /// How many looks at the job, once it is unloaded, find it still loaded
    /// while its process ends its sessions.
    pub(super) looks_to_end: usize,
    /// The last exit the listener writes as its process ends.
    pub(super) exits_with: Option<&'static str>,
    /// The calls that fail.
    pub(super) failing: &'static [&'static str],
    /// Who listened on the listener's port when Serve mapped the sharing port.
    pub(super) listening_when_mapped: Option<Listener>,
}

/// A machine signed in to a tailnet that names machines and certifies them.
pub(super) fn connected() -> Status {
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

pub(super) fn sharable() -> Mac {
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
pub(super) struct Underway {
    answering: Option<(PathBuf, usize)>,
    ending: Option<usize>,
}

pub(super) struct Fake {
    mac: Mutex<Mac>,
    underway: Mutex<Underway>,
    calls: Mutex<Vec<&'static str>>,
    /// Where the listener writes its last exit.
    last_exit: Option<PathBuf>,
    /// Holds every piece's answer back until each has been asked for.
    asked_together: Option<Barrier>,
}

/// The pieces of sharing that a look asks for without first hearing of another.
const PIECES: usize = 5;

impl Fake {
    pub(super) fn of(mac: Mac) -> Self {
        Self {
            mac: Mutex::new(mac),
            underway: Mutex::new(Underway::default()),
            calls: Mutex::new(Vec::new()),
            last_exit: None,
            asked_together: None,
        }
    }

    pub(super) fn writing_its_last_exit_to(mut self, path: &Path) -> Self {
        self.last_exit = Some(path.to_owned());
        self
    }

    pub(super) fn answering_once_every_piece_is_asked_for(mut self) -> Self {
        self.asked_together = Some(Barrier::new(PIECES));
        self
    }

    async fn once_asked<T>(&self, answer: T) -> T {
        if let Some(asked_together) = &self.asked_together {
            asked_together.wait().await;
        }

        answer
    }

    pub(super) fn mac(&self) -> std::sync::MutexGuard<'_, Mac> {
        self.mac.lock().unwrap()
    }

    fn called(&self, call: &'static str) -> Result<(), TrunkError> {
        self.calls.lock().unwrap().push(call);
        self.answered(call)
    }

    fn answered(&self, call: &'static str) -> Result<(), TrunkError> {
        if self.mac().failing.contains(&call) {
            return Err(TrunkError::new(
                Code::SharingUnanswered,
                format!("{call} failed"),
            ));
        }
        Ok(())
    }

    pub(super) fn calls(&self) -> Vec<&'static str> {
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
    fn tailscale(&self) -> impl Future<Output = Result<Status, TrunkError>> + Send {
        self.once_asked(self.mac().tailscale.clone())
    }

    fn sign_ins(&self) -> impl Future<Output = Result<SignIns, TrunkError>> + Send {
        if let Err(why) = self.answered("accounts") {
            return self.once_asked(Err(why));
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

        self.once_asked(Ok(sign_ins))
    }

    fn mapping(&self) -> impl Future<Output = Result<Option<String>, TrunkError>> + Send {
        std::future::ready(
            self.answered("mapping")
                .map(|()| self.mac().mapping.clone()),
        )
    }

    fn map(&self, target: &str) -> impl Future<Output = Result<(), TrunkError>> + Send {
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

    fn unmap(&self) -> impl Future<Output = Result<(), TrunkError>> + Send {
        let called = self.called("unmap");
        if called.is_ok() {
            self.mac().mapping = None;
        }
        std::future::ready(called)
    }

    fn loaded(&self) -> impl Future<Output = Result<bool, TrunkError>> + Send {
        if let Err(why) = self.answered("loaded") {
            return self.once_asked(Err(why));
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
        self.once_asked(Ok(loaded))
    }

    fn disabled(&self) -> impl Future<Output = Result<bool, TrunkError>> + Send {
        self.once_asked(self.answered("disabled").map(|()| self.mac().disabled))
    }

    fn bootstrap(&self, plist: &Path) -> impl Future<Output = Result<(), TrunkError>> + Send {
        let mut called = self.called("bootstrap");
        if called.is_ok() && self.mac().loaded {
            called = Err(TrunkError::new(
                Code::SharingUnanswered,
                "the job is still loaded",
            ));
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

    fn bootout(&self) -> impl Future<Output = Result<(), TrunkError>> + Send {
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

    fn listener(&self) -> impl Future<Output = Result<Listener, TrunkError>> + Send {
        if let Err(why) = self.answered("listener") {
            return self.once_asked(Err(why));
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
        self.once_asked(Ok(listener))
    }

    fn port_answers(&self) -> impl Future<Output = bool> + Send {
        std::future::ready(self.mac().another_account_listens)
    }

    fn host_name(&self) -> Option<String> {
        self.mac().host_name.map(str::to_owned)
    }
}

pub(super) struct Home {
    _directory: tempfile::TempDir,
    pub(super) places: Places,
}

pub(super) fn home() -> Home {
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
    pub(super) fn host(&self) -> Host {
        Host::Mac(self.places.clone())
    }

    pub(super) fn with_plist(self) -> Self {
        self.with_plist_running(Path::new(PROGRAM))
    }

    pub(super) fn with_plist_running(self, program: &Path) -> Self {
        std::fs::create_dir_all(self.places.plist.parent().unwrap()).unwrap();
        std::fs::write(
            &self.places.plist,
            agent::written(program, &self.places.data),
        )
        .unwrap();
        self
    }

    pub(super) fn with_secret(self) -> Self {
        secret().write(&self.places.secret).unwrap();
        self
    }

    /// What Serve maps the sharing port to behind the secret written here.
    pub(super) fn mapped(&self) -> String {
        Secret::read(&self.places.secret).unwrap().target(TARGET)
    }
}

/// What Serve maps the sharing port to once an earlier Turn On mapped it.
pub(super) fn mapped() -> String {
    format!("{TARGET}/an-earlier-secret-0123456789abcdef")
}

pub(super) fn secret() -> Secret {
    Secret::fresh().unwrap()
}

pub(super) fn on() -> Mac {
    Mac {
        mapping: Some(mapped()),
        loaded: true,
        listener: Listener::Program(PROGRAM.into()),
        ..sharable()
    }
}

/// Waits whose looks follow one another at once, with deadlines of type `Expiry`.
pub(super) type AtOnce<Expiry> = Waits<fn() -> Ready<()>, fn(Wait) -> Expiry>;

/// A deadline of either kind.
pub(super) type Either = Pin<Box<dyn Future<Output = ()> + Send>>;

/// Looks that follow one another at once, with deadlines that never pass.
pub(super) fn patient() -> AtOnce<Pending<()>> {
    Waits {
        look_again: at_once,
        deadline: |_| std::future::pending(),
    }
}

/// Looks that follow one another at once, with deadlines already passed.
pub(super) fn hurried() -> AtOnce<Ready<()>> {
    Waits {
        look_again: at_once,
        deadline: |_| std::future::ready(()),
    }
}

/// Looks that follow one another at once, with the wait for a listener to
/// answer already over and the wait for one to stop never over.
pub(super) fn hurried_to_listen() -> AtOnce<Either> {
    Waits {
        look_again: at_once,
        deadline: |wait| match wait {
            Wait::Listening => Box::pin(std::future::ready(())),
            Wait::Stopping => Box::pin(std::future::pending()),
        },
    }
}

/// The pause between two looks, which a test does not wait out.
pub(super) fn at_once() -> Ready<()> {
    std::future::ready(())
}
