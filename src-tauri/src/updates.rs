mod cancellation;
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
mod stage;
mod startup;

use std::sync::{Mutex, MutexGuard};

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

use cancellation::Cancellation;
use record::Record;
use stage::{Offer, Progress, Stage};
use trunk_update_release::Target;

use crate::event::Event;

pub(crate) const UPDATES_CHANGED: Event<UpdateStatus> = Event::named("updates-changed");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "UpdatePhase")]
#[serde(rename_all = "snake_case")]
enum Phase {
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

#[derive(Default)]
pub(crate) struct UpdateState(Mutex<Coordinator>);

impl UpdateState {
    fn of<R: Runtime>(app: &AppHandle<R>) -> MutexGuard<'_, Coordinator> {
        app.state::<Self>().inner().0.lock().unwrap()
    }
}

pub(crate) fn status<R: Runtime>(app: &AppHandle<R>) -> UpdateStatus {
    UpdateState::of(app).status()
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
        .is_ok_and(|coordinator| matches!(coordinator.stage, Stage::Recovery { .. }))
}

pub(crate) fn cancel<R: Runtime>(app: &AppHandle<R>) -> UpdateStatus {
    let coordinator = UpdateState::of(app);
    if let Some(cancellation) = coordinator.stage.cancellation() {
        cancellation.cancel();
    }

    coordinator.emit(app)
}

struct Coordinator {
    current_version: String,
    target: Option<Target>,
    record: Record,
    stage: Stage,
}

impl Default for Coordinator {
    fn default() -> Self {
        Self {
            current_version: env!("CARGO_PKG_VERSION").into(),
            target: None,
            record: Record::default(),
            stage: Stage::default(),
        }
    }
}

impl Coordinator {
    fn status(&self) -> UpdateStatus {
        let release = self.stage.release();
        let Progress { downloaded, total } = self.stage.progress();

        UpdateStatus {
            phase: self.phase(),
            current_version: self.current_version.clone(),
            version: release.as_ref().map(|release| release.version.clone()),
            notes: release.and_then(|release| release.notes),
            message: self.stage.message(),
            downloaded,
            total,
            eligible: self.target.is_some() && self.stage.by_hand().is_none(),
        }
    }

    const fn phase(&self) -> Phase {
        match &self.stage {
            Stage::Resting { offer, .. } => match offer {
                Offer::Nothing if self.target.is_some() => Phase::Idle,
                Offer::Nothing => Phase::Manual,
                Offer::ByHand(_) | Offer::Installable(_) => Phase::Available,
                Offer::Downloaded(_) => Phase::Ready,
            },
            Stage::Checking { .. } => Phase::Checking,
            Stage::Downloading { .. } => Phase::Downloading,
            Stage::Preparing(_) => Phase::Preparing,
            Stage::Installing(_) => Phase::Installing,
            Stage::Recovery { .. } => Phase::Recovery,
        }
    }

    /// Hands the offer to the step that starts, unless another one is under way.
    fn leave_rest(
        &mut self,
        next: impl FnOnce(Offer, Cancellation) -> Stage,
    ) -> Result<Cancellation, TrunkError> {
        if !matches!(self.stage, Stage::Resting { .. }) {
            return Err(TrunkError::new(
                Code::UpdateActive,
                "Another update action is active, or this installation requires a manual update",
            ));
        }

        let cancellation = Cancellation::default();
        self.stage = next(self.take_offer(), cancellation.clone());

        Ok(cancellation)
    }

    /// Ends the step under way. Nothing but quitting ends a recovery.
    fn settle(&mut self, outcome: impl FnOnce(Offer) -> (Offer, Option<String>)) {
        if matches!(self.stage, Stage::Recovery { .. }) {
            return;
        }

        let (offer, message) = outcome(self.take_offer());
        self.stage = Stage::Resting { offer, message };
    }

    fn hold_for_recovery(&mut self, error: TrunkError) {
        self.stage = Stage::Recovery {
            offer: self.take_offer(),
            error,
        };
    }

    fn take_offer(&mut self) -> Offer {
        std::mem::take(&mut self.stage).into_offer()
    }

    fn emit<R: Runtime>(&self, app: &AppHandle<R>) -> UpdateStatus {
        let snapshot = self.status();
        UPDATES_CHANGED.emit(app, &snapshot);

        snapshot
    }
}
