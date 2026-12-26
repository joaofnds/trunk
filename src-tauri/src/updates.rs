mod check;
mod download;
mod feed;
#[cfg(test)]
mod fixture;
mod install;
mod installation;
#[cfg(target_os = "macos")]
mod mac_os;
mod network;
mod readiness;
mod record;
#[cfg(target_os = "macos")]
mod relaunch;
mod releases;
mod resume;
mod startup;

use std::sync::{Arc, Mutex, MutexGuard};

use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::{Code, TrunkError};
use ts_rs::TS;

pub(crate) use check::check;
pub(crate) use download::download;
pub(crate) use install::drained;
pub(crate) use install::{abort, install, prepare};
pub(crate) use readiness::ready;
pub use releases::ReleaseSource;
pub use resume::resume_after_update;
pub(crate) use startup::initialize;

use network::Cancellation;
use record::Record;
use tauri_plugin_updater::Update;
use trunk_update_release::Target;

use crate::activity::UpdatePermit;
use crate::event::Event;

pub(crate) const UPDATES_CHANGED: Event<UpdateStatus> = Event::named("updates-changed");

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "UpdatePhase")]
#[serde(rename_all = "snake_case")]
enum Phase {
    #[default]
    Manual,
    Idle,
    Checking,
    Available,
    Downloading,
    Ready,
    Preparing,
    Installing,
    Recovery,
}

#[derive(Clone, Serialize, TS)]
pub(crate) struct UpdateStatus {
    phase: Phase,
    current_version: String,
    version: Option<String>,
    notes: Option<String>,
    message: Option<String>,
    downloaded: u64,
    total: Option<u64>,
    eligible: bool,
}

impl Default for UpdateStatus {
    fn default() -> Self {
        Self {
            phase: Phase::Manual,
            current_version: env!("CARGO_PKG_VERSION").into(),
            version: None,
            notes: None,
            message: None,
            downloaded: 0,
            total: None,
            eligible: false,
        }
    }
}

#[derive(Default)]
pub(crate) struct UpdateState(Mutex<Coordinator>);

impl UpdateState {
    fn of<R: Runtime>(app: &AppHandle<R>) -> MutexGuard<'_, Coordinator> {
        app.state::<Self>().inner().0.lock().unwrap()
    }
}

pub(crate) fn status<R: Runtime>(app: &AppHandle<R>) -> UpdateStatus {
    UpdateState::of(app).status.clone()
}

pub(crate) fn allow_exit<R: Runtime>(app: &AppHandle<R>) -> bool {
    if app.state::<crate::activity::ActivityState>().begin_exit() {
        return true;
    }

    // Native window queries can wait for the event loop. Never make that loop
    // wait for a coordinator lock held by the worker doing those queries.
    app.state::<UpdateState>()
        .0
        .try_lock()
        .is_ok_and(|coordinator| coordinator.status.phase == Phase::Recovery)
}

pub(crate) fn cancel<R: Runtime>(app: &AppHandle<R>) -> UpdateStatus {
    let coordinator = UpdateState::of(app);
    if let Some(cancellation) = &coordinator.cancellation {
        cancellation.cancel();
    }

    coordinator.emit(app)
}

#[derive(Default)]
struct Coordinator {
    status: UpdateStatus,
    target: Option<Target>,
    record: Record,
    candidate: Option<Update>,
    release: Option<releases::Release>,
    bytes: Option<Arc<Vec<u8>>>,
    cancellation: Option<Cancellation>,
    preparation: Option<UpdatePermit>,
    startup_error: Option<TrunkError>,
}

impl Coordinator {
    const fn resting_phase(&self) -> Phase {
        if self.bytes.is_some() {
            Phase::Ready
        } else if self.candidate.is_some() || self.release.is_some() {
            Phase::Available
        } else if self.status.eligible {
            Phase::Idle
        } else {
            Phase::Manual
        }
    }

    fn available(&self) -> Result<(), TrunkError> {
        if matches!(
            self.status.phase,
            Phase::Manual | Phase::Idle | Phase::Available | Phase::Ready
        ) {
            return Ok(());
        }

        Err(TrunkError::new(
            Code::UpdateActive,
            "Another update action is active, or this installation requires a manual update",
        ))
    }

    fn begin_installable(&mut self, phase: Phase) -> Result<(Cancellation, Target), TrunkError> {
        self.available()?;
        let target = self.target.ok_or_else(installation::unsupported)?;

        Ok((self.start(phase), target))
    }

    fn start(&mut self, phase: Phase) -> Cancellation {
        let cancellation = Cancellation::default();
        self.cancellation = Some(cancellation.clone());
        self.status.phase = phase;
        self.status.message = None;

        cancellation
    }

    /// Ends the step under way. Nothing but quitting ends a recovery.
    fn settle(&mut self, message: Option<String>) {
        self.cancellation = None;
        if self.status.phase == Phase::Recovery {
            return;
        }

        self.status.eligible = self.target.is_some() && self.release.is_none();
        self.status.phase = self.resting_phase();
        self.status.message = message;
    }

    fn offer(&mut self, version: String, notes: Option<String>) {
        self.status.version = Some(version);
        self.status.notes = notes;
        self.status.downloaded = 0;
        self.status.total = None;
    }

    fn withdraw(&mut self) {
        self.candidate = None;
        self.release = None;
        self.bytes = None;
        self.status.version = None;
        self.status.notes = None;
        self.status.downloaded = 0;
        self.status.total = None;
    }

    fn emit<R: Runtime>(&self, app: &AppHandle<R>) -> UpdateStatus {
        let snapshot = self.status.clone();
        UPDATES_CHANGED.emit(app, &snapshot);

        snapshot
    }
}

#[cfg(test)]
mod tests;
