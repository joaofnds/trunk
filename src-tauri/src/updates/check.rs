use std::future::Future;

use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_updater::Update;
use trunk_git::error::{Code, TrunkError};
use trunk_update_release::Target;

use super::{
    Coordinator, Phase, ReleaseSource, UpdateState, UpdateStatus, feed,
    network::{self, Cancellation},
    releases::{self, Release},
};

const UP_TO_DATE: &str = "Trunk is up to date";

pub(crate) async fn check<R: Runtime>(app: AppHandle<R>) -> Result<UpdateStatus, TrunkError> {
    let source = app.state::<ReleaseSource>().inner().clone();

    check_with_sources(
        app,
        |cancel| async move { network::latest_release(&source, cancel).await },
        |app, target, cancel| async move { feed::discover(&app, target, cancel).await },
    )
    .await
}

async fn check_with_sources<R, ReleaseFuture, CandidateFuture>(
    app: AppHandle<R>,
    fetch: impl FnOnce(Cancellation) -> ReleaseFuture,
    discovery: impl FnOnce(AppHandle<R>, Target, Cancellation) -> CandidateFuture,
) -> Result<UpdateStatus, TrunkError>
where
    R: Runtime,
    ReleaseFuture: Future<Output = Result<Vec<u8>, TrunkError>>,
    CandidateFuture: Future<Output = Result<Option<Update>, TrunkError>>,
{
    let installs = UpdateState::of(&app).target.is_some();
    if !installs {
        return check_release_with_fetch(app, fetch).await;
    }

    match check_with_discovery(app.clone(), discovery).await {
        Err(error) if leaves_no_update(&app, &error) => check_release_with_fetch(app, fetch).await,
        checked => checked,
    }
}

/// A release can stop serving this target, and without the public notice its copies would never
/// hear of another version.
fn leaves_no_update<R: Runtime>(app: &AppHandle<R>, error: &TrunkError) -> bool {
    matches!(error.code, Code::UpdateUntrusted | Code::UpdateUndelivered)
        && UpdateState::of(app).candidate.is_none()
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

    coordinator.offer(release.version.clone(), release.notes.clone());
    coordinator.release = Some(release);

    None
}

async fn check_with_discovery<R, F, Fut>(
    app: AppHandle<R>,
    discovery: F,
) -> Result<UpdateStatus, TrunkError>
where
    R: Runtime,
    F: FnOnce(AppHandle<R>, Target, Cancellation) -> Fut,
    Fut: Future<Output = Result<Option<Update>, TrunkError>>,
{
    let (cancel, target) = begin_discovery(&app)?;

    let found = discovery(app.clone(), target, cancel).await;

    let mut coordinator = UpdateState::of(&app);
    let settled = found.map(|candidate| accept_candidate(&mut coordinator, candidate));
    finish(&app, &mut coordinator, settled)
}

fn begin_discovery<R: Runtime>(app: &AppHandle<R>) -> Result<(Cancellation, Target), TrunkError> {
    let mut coordinator = UpdateState::of(app);
    let begun = coordinator.begin_installable(Phase::Checking)?;
    coordinator.emit(app);
    drop(coordinator);

    Ok(begun)
}

fn accept_candidate(coordinator: &mut Coordinator, candidate: Option<Update>) -> Option<String> {
    if coordinator.bytes.is_some() {
        return Some("The downloaded update is ready to install".into());
    }

    let Some(candidate) = candidate else {
        coordinator.withdraw();
        return Some(UP_TO_DATE.into());
    };

    let notes = candidate.body.as_deref().map(releases::shown_notes);
    coordinator.offer(candidate.version.clone(), notes);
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
