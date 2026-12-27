use std::sync::Arc;

use tauri_plugin_updater::Update;
use trunk_git::error::TrunkError;

use super::cancellation::Cancellation;
use super::releases::{self, Release};

/// What an update is doing, with what that step needs.
pub(super) enum Stage {
    Resting {
        offer: Offer,
        message: Option<String>,
    },
    Checking {
        offer: Offer,
        cancellation: Cancellation,
    },
    Downloading {
        update: Update,
        progress: Progress,
        cancellation: Cancellation,
    },
    Preparing(Download),
    Installing(Download),
    /// Saved data did not open after an update, and quitting is all that is left.
    Recovery {
        offer: Offer,
        error: TrunkError,
    },
}

/// The newer version Trunk knows of, and what this copy can do with it.
#[derive(Default)]
pub(super) enum Offer {
    #[default]
    Nothing,
    ByHand(Release),
    Installable(Update),
    Downloaded(Download),
}

#[derive(Clone)]
pub(super) struct Download {
    pub(super) update: Update,
    pub(super) bytes: Arc<Vec<u8>>,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Progress {
    pub(super) downloaded: u64,
    pub(super) total: Option<u64>,
}

impl Default for Stage {
    fn default() -> Self {
        Self::Resting {
            offer: Offer::Nothing,
            message: None,
        }
    }
}

impl Stage {
    pub(super) fn into_offer(self) -> Offer {
        match self {
            Self::Resting { offer, .. }
            | Self::Checking { offer, .. }
            | Self::Recovery { offer, .. } => offer,
            Self::Downloading { update, .. } => Offer::Installable(update),
            Self::Preparing(download) | Self::Installing(download) => Offer::Downloaded(download),
        }
    }

    pub(super) fn release(&self) -> Option<Release> {
        self.by_hand()
            .cloned()
            .or_else(|| self.installable().map(released))
    }

    pub(super) const fn by_hand(&self) -> Option<&Release> {
        match self.offer() {
            Some(Offer::ByHand(release)) => Some(release),
            _ => None,
        }
    }

    pub(super) const fn installable(&self) -> Option<&Update> {
        match self {
            Self::Downloading { update, .. } => Some(update),
            Self::Preparing(download) | Self::Installing(download) => Some(&download.update),
            Self::Resting { offer, .. }
            | Self::Checking { offer, .. }
            | Self::Recovery { offer, .. } => offer.installable(),
        }
    }

    const fn offer(&self) -> Option<&Offer> {
        match self {
            Self::Resting { offer, .. }
            | Self::Checking { offer, .. }
            | Self::Recovery { offer, .. } => Some(offer),
            Self::Downloading { .. } | Self::Preparing(_) | Self::Installing(_) => None,
        }
    }

    pub(super) fn message(&self) -> Option<String> {
        match self {
            Self::Resting { message, .. } => message.clone(),
            Self::Recovery { error, .. } => Some(format!(
                "{error}. Quit Trunk and recover the saved data before continuing."
            )),
            Self::Checking { .. }
            | Self::Downloading { .. }
            | Self::Preparing(_)
            | Self::Installing(_) => None,
        }
    }

    pub(super) fn progress(&self) -> Progress {
        match self {
            Self::Downloading { progress, .. } => *progress,
            _ => Progress::default(),
        }
    }

    pub(super) const fn cancellation(&self) -> Option<&Cancellation> {
        match self {
            Self::Checking { cancellation, .. } | Self::Downloading { cancellation, .. } => {
                Some(cancellation)
            }
            Self::Resting { .. }
            | Self::Preparing(_)
            | Self::Installing(_)
            | Self::Recovery { .. } => None,
        }
    }
}

impl Offer {
    const fn installable(&self) -> Option<&Update> {
        match self {
            Self::Installable(update) => Some(update),
            Self::Downloaded(download) => Some(&download.update),
            Self::Nothing | Self::ByHand(_) => None,
        }
    }
}

fn released(update: &Update) -> Release {
    Release {
        version: update.version.clone(),
        notes: update.body.as_deref().map(releases::shown_notes),
    }
}
