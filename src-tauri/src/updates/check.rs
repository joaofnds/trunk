use std::future::Future;

use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::{Code, TrunkError};

use super::{
    Coordinator, Phase, ReleaseSource, UpdateState, UpdateStatus,
    feed::{self, Candidate},
    network::{self, Cancellation},
    releases::{self, Release},
};

const UP_TO_DATE: &str = "Trunk is up to date";

pub(crate) async fn check<R: Runtime>(app: AppHandle<R>) -> Result<UpdateStatus, TrunkError> {
    let source = app.state::<ReleaseSource>().inner().clone();

    check_with_sources(
        app,
        |cancel| async move { network::latest_release(&source, cancel).await },
        |app, target, cancel| async move { feed::discover(&app, &target, cancel).await },
    )
    .await
}

async fn check_with_sources<R, ReleaseFuture, CandidateFuture>(
    app: AppHandle<R>,
    fetch: impl FnOnce(Cancellation) -> ReleaseFuture,
    discovery: impl FnOnce(AppHandle<R>, String, Cancellation) -> CandidateFuture,
) -> Result<UpdateStatus, TrunkError>
where
    R: Runtime,
    ReleaseFuture: Future<Output = Result<Vec<u8>, TrunkError>>,
    CandidateFuture: Future<Output = Result<Option<Candidate>, TrunkError>>,
{
    let installs_updates = UpdateState::of(&app).installs_updates();
    if installs_updates {
        return check_with_discovery(app, discovery).await;
    }

    check_release_with_fetch(app, fetch).await
}

async fn check_release_with_fetch<R, F, Fut>(
    app: AppHandle<R>,
    fetch: F,
) -> Result<UpdateStatus, TrunkError>
where
    R: Runtime,
    F: FnOnce(Cancellation) -> Fut,
    Fut: Future<Output = Result<Vec<u8>, TrunkError>>,
{
    let (cancel, current) = begin_release_check(&app)?;

    let found = fetch(cancel)
        .await
        .and_then(|bytes| releases::newer(&bytes, &current));

    let mut coordinator = UpdateState::of(&app);
    let settled = found.map(|release| accept_release(&mut coordinator, release));
    finish(&app, &mut coordinator, settled)
}

fn begin_release_check<R: Runtime>(
    app: &AppHandle<R>,
) -> Result<(Cancellation, String), TrunkError> {
    let mut coordinator = UpdateState::of(app);
    coordinator.available()?;
    if coordinator.installs_updates() {
        return Err(TrunkError::new(
            Code::UpdateStale,
            "Update settings changed. Check for updates again.",
        ));
    }

    let cancel = coordinator.start(Phase::Checking);
    let current = coordinator.emit(app).current_version;
    drop(coordinator);

    Ok((cancel, current))
}

fn accept_release(coordinator: &mut Coordinator, release: Option<Release>) -> Option<String> {
    let Some(release) = release else {
        coordinator.withdraw();
        return Some(UP_TO_DATE.into());
    };

    coordinator.offer(release.version.clone(), release.notes.clone(), None);
    coordinator.release = Some(release);

    None
}

async fn check_with_discovery<R, F, Fut>(
    app: AppHandle<R>,
    discovery: F,
) -> Result<UpdateStatus, TrunkError>
where
    R: Runtime,
    F: FnOnce(AppHandle<R>, String, Cancellation) -> Fut,
    Fut: Future<Output = Result<Option<Candidate>, TrunkError>>,
{
    let (cancel, target) = begin_discovery(&app)?;

    let found = discovery(app.clone(), target, cancel).await;

    let mut coordinator = UpdateState::of(&app);
    let settled = found.map(|candidate| accept_candidate(&mut coordinator, candidate));
    finish(&app, &mut coordinator, settled)
}

fn begin_discovery<R: Runtime>(app: &AppHandle<R>) -> Result<(Cancellation, String), TrunkError> {
    let mut coordinator = UpdateState::of(app);
    let target = coordinator.installed()?.target.clone();
    let cancel = coordinator.begin_installable(Phase::Checking)?;
    coordinator.emit(app);
    drop(coordinator);

    Ok((cancel, target))
}

fn accept_candidate(coordinator: &mut Coordinator, candidate: Option<Candidate>) -> Option<String> {
    if coordinator.bytes.is_some() {
        return Some("The downloaded update is ready to install".into());
    }

    let Some(candidate) = candidate else {
        coordinator.withdraw();
        return Some(UP_TO_DATE.into());
    };

    let notes = candidate.update.body.as_deref().map(releases::shown_notes);
    coordinator.offer(
        candidate.update.version.clone(),
        notes,
        Some(candidate.artifact.size),
    );
    coordinator.candidate = Some(candidate);
    coordinator.release = None;

    None
}

fn finish<R: Runtime>(
    app: &AppHandle<R>,
    coordinator: &mut Coordinator,
    settled: Result<Option<String>, TrunkError>,
) -> Result<UpdateStatus, TrunkError> {
    let (message, failure) = match settled {
        Ok(message) => (message, None),
        Err(error) => (Some(error.message.clone()), Some(error)),
    };
    coordinator.settle(message);
    let snapshot = coordinator.emit(app);

    failure.map_or(Ok(snapshot), Err)
}

#[cfg(test)]
mod tests;
