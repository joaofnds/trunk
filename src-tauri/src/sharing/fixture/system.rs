//! The Mac's launchd, Tailscale and accounts, answering from a [`Mac`] a test set up.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use tokio::sync::Barrier;
use trunk_git::error::{Code, TrunkError};

use super::Mac;
use crate::serve::accounts::{Account, SignIns};
use crate::serve::last_exit;
use crate::sharing::agent;
use crate::sharing::system::{Listener, System};
use crate::tailscale::Status;

/// A listener on its way up or down, and how many more looks it takes.
#[derive(Default)]
pub(in crate::sharing) struct Underway {
    answering: Option<(PathBuf, usize)>,
    ending: Option<usize>,
}

pub(in crate::sharing) struct Fake {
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
    pub(in crate::sharing) fn of(mac: Mac) -> Self {
        Self {
            mac: Mutex::new(mac),
            underway: Mutex::new(Underway::default()),
            calls: Mutex::new(Vec::new()),
            last_exit: None,
            asked_together: None,
        }
    }

    pub(in crate::sharing) fn writing_its_last_exit_to(mut self, path: &Path) -> Self {
        self.last_exit = Some(path.to_owned());
        self
    }

    pub(in crate::sharing) fn answering_once_every_piece_is_asked_for(mut self) -> Self {
        self.asked_together = Some(Barrier::new(PIECES));
        self
    }

    async fn once_asked<T>(&self, answer: T) -> T {
        if let Some(asked_together) = &self.asked_together {
            asked_together.wait().await;
        }

        answer
    }

    pub(in crate::sharing) fn mac(&self) -> std::sync::MutexGuard<'_, Mac> {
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

    pub(in crate::sharing) fn calls(&self) -> Vec<&'static str> {
        self.calls.lock().unwrap().clone()
    }

    /// The listener's process ends, writing its last exit as the real one does.
    fn ended(&self, mac: &mut Mac) {
        mac.loaded = false;
        if let (Some(path), Some(reason)) = (&self.last_exit, mac.exits_with) {
            last_exit::write(path, SystemTime::UNIX_EPOCH, reason).unwrap();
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
