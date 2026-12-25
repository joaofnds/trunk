use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tauri::{AppHandle, Runtime};
use trunk_git::error::{Code, TrunkError};
use trunk_update_release::MAX_ARTIFACT_BYTES;

use super::{
    Phase, UpdateState, UpdateStatus,
    feed::{Candidate, untrusted},
    network::{self, Bounds, Cancellation},
};

pub(crate) async fn download<R: Runtime>(
    app: AppHandle<R>,
    version: &str,
) -> Result<UpdateStatus, TrunkError> {
    let (cancel, candidate) = begin(&app, version)?;
    let gate = ProgressGate::default();

    let result = network::fetch(
        candidate.update.download_url.as_str(),
        Bounds {
            bytes: usize::try_from(MAX_ARTIFACT_BYTES).expect("an artifact fits in memory"),
            time: Duration::from_secs(300),
        },
        cancel,
        |downloaded, total| {
            let progress = Progress {
                downloaded,
                total: total.unwrap_or(candidate.artifact.size),
            };
            report(&app, &gate, progress);
        },
    )
    .await
    .and_then(|bytes| verified(&candidate, bytes));

    let mut coordinator = UpdateState::of(&app);
    let message = match result {
        Ok(bytes) => {
            coordinator.bytes = Some(Arc::new(bytes));
            None
        }
        Err(error) => Some(error.message),
    };
    coordinator.settle(message);

    Ok(coordinator.emit(&app))
}

fn begin<R: Runtime>(
    app: &AppHandle<R>,
    version: &str,
) -> Result<(Cancellation, Candidate), TrunkError> {
    let mut coordinator = UpdateState::of(app);
    let candidate = coordinator
        .candidate
        .as_ref()
        .filter(|candidate| candidate.update.version == version)
        .ok_or_else(|| {
            TrunkError::new(
                Code::UpdateStale,
                "Check for updates again before downloading",
            )
        })?
        .clone();
    if coordinator.bytes.is_some() {
        return Err(TrunkError::new(
            Code::UpdateActive,
            "An update is already downloaded",
        ));
    }

    let cancel = coordinator.begin_installable(Phase::Downloading)?;
    coordinator.status.downloaded = 0;
    coordinator.emit(app);
    drop(coordinator);

    Ok((cancel, candidate))
}

fn report<R: Runtime>(app: &AppHandle<R>, gate: &ProgressGate, progress: Progress) {
    let mut coordinator = UpdateState::of(app);
    coordinator.status.downloaded = progress.downloaded;
    coordinator.status.total = Some(progress.total);
    if gate.admit(progress).is_some() {
        coordinator.emit(app);
    }
}

fn verified(candidate: &Candidate, bytes: Vec<u8>) -> Result<Vec<u8>, TrunkError> {
    if bytes.len() as u64 != candidate.artifact.size
        || trunk_update_release::sha256(&bytes) != candidate.artifact.hash
    {
        return Err(untrusted(
            "The downloaded update does not match the release metadata",
        ));
    }

    candidate
        .update
        .verify(&bytes)
        .map_err(|_| untrusted("The update signature or signed version is invalid"))?;

    Ok(bytes)
}

/// How many bytes of a download have arrived.
#[derive(Clone, Copy)]
struct Progress {
    downloaded: u64,
    total: u64,
}

/// Lets a download's progress through when the whole percent the update panel
/// shows for it changes, so a download sends about a hundred updates rather
/// than one for every chunk the network hands over.
struct ProgressGate(AtomicU64);

impl Default for ProgressGate {
    fn default() -> Self {
        Self(AtomicU64::new(u64::MAX))
    }
}

impl ProgressGate {
    /// The percent to show, rounded as the panel rounds it, or `None` when the panel
    /// already shows it.
    fn admit(&self, Progress { downloaded, total }: Progress) -> Option<u64> {
        let percent = if total == 0 {
            0
        } else {
            (downloaded.saturating_mul(200).saturating_add(total) / total.saturating_mul(2))
                .min(100)
        };

        (self.0.swap(percent, Ordering::Relaxed) != percent).then_some(percent)
    }
}

#[cfg(test)]
mod tests;
