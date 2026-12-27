use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tauri::{AppHandle, Runtime};
use tauri_plugin_updater::Update;
use trunk_git::error::{Code, TrunkError};
use trunk_update_release::MAX_PACKAGE_BYTES;

use super::{
    UpdateState, UpdateStatus,
    cancellation::Cancellation,
    feed::verify,
    network::{self, Bounds},
    stage::{Download, Offer, Progress, Stage},
};

pub(crate) async fn download<R: Runtime>(
    app: AppHandle<R>,
    version: &str,
) -> Result<UpdateStatus, TrunkError> {
    let panel = app.clone();

    download_with(app, version, |update, cancel| async move {
        let gate = ProgressGate::default();
        let bounds = Bounds {
            bytes: usize::try_from(MAX_PACKAGE_BYTES).expect("a package fits in memory"),
            time: Duration::from_secs(300),
        };

        network::fetch(
            update.download_url.as_str(),
            bounds,
            cancel,
            |downloaded, total| report(&panel, &gate, Progress { downloaded, total }),
        )
        .await
    })
    .await
}

async fn download_with<R, F, Fut>(
    app: AppHandle<R>,
    version: &str,
    fetch: F,
) -> Result<UpdateStatus, TrunkError>
where
    R: Runtime,
    F: FnOnce(Update, Cancellation) -> Fut,
    Fut: Future<Output = Result<Vec<u8>, TrunkError>>,
{
    let (cancel, update) = begin(&app, version)?;

    let fetched = fetch(update.clone(), cancel)
        .await
        .and_then(|bytes| verify(&update, &bytes).map(|()| Arc::new(bytes)));

    let mut coordinator = UpdateState::of(&app);
    coordinator.settle(|held| match fetched {
        Ok(bytes) => (Offer::Downloaded(Download { update, bytes }), None),
        Err(error) => (held, Some(error.message)),
    });

    Ok(coordinator.emit(&app))
}

fn begin<R: Runtime>(
    app: &AppHandle<R>,
    version: &str,
) -> Result<(Cancellation, Update), TrunkError> {
    let mut coordinator = UpdateState::of(app);
    let update = coordinator
        .stage
        .installable()
        .filter(|update| update.version == version)
        .ok_or_else(|| {
            TrunkError::new(
                Code::UpdateStale,
                "Check for updates again before downloading",
            )
        })?
        .clone();
    if matches!(
        coordinator.stage,
        Stage::Resting {
            offer: Offer::Downloaded(_),
            ..
        }
    ) {
        return Err(TrunkError::new(
            Code::UpdateActive,
            "An update is already downloaded",
        ));
    }

    let cancel = coordinator.leave_rest(|_, cancellation| Stage::Downloading {
        update: update.clone(),
        progress: Progress::default(),
        cancellation,
    })?;
    coordinator.emit(app);
    drop(coordinator);

    Ok((cancel, update))
}

fn report<R: Runtime>(app: &AppHandle<R>, gate: &ProgressGate, progress: Progress) {
    let mut coordinator = UpdateState::of(app);
    if let Stage::Downloading {
        progress: shown, ..
    } = &mut coordinator.stage
    {
        *shown = progress;
    }

    if gate.admit(progress).is_some() {
        coordinator.emit(app);
    }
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
    fn admit(&self, Progress { downloaded, total }: Progress) -> Option<u64> {
        let percent = total.filter(|total| *total > 0).map_or(0, |total| {
            (downloaded.saturating_mul(200).saturating_add(total) / total.saturating_mul(2))
                .min(100)
        });

        (self.0.swap(percent, Ordering::Relaxed) != percent).then_some(percent)
    }
}

#[cfg(test)]
mod tests;
