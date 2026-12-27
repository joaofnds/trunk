use std::future::Future;

use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_updater::Update;
use trunk_git::error::{Code, TrunkError};
use trunk_update_release::Target;

use super::{
    Coordinator, ReleaseSource, UpdateState, UpdateStatus,
    cancellation::Cancellation,
    feed, installation, network,
    releases::{self, Release},
    stage::{Offer, Stage},
};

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
        && UpdateState::of(app).stage.installable().is_none()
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

    finish(&app, found, |_, release| offer_by_hand(release))
}

fn begin_release_check<R: Runtime>(
    app: &AppHandle<R>,
) -> Result<(Cancellation, String), TrunkError> {
    let mut coordinator = UpdateState::of(app);
    let cancel = start(&mut coordinator)?;
    let current = coordinator.emit(app).current_version;
    drop(coordinator);

    Ok((cancel, current))
}

fn offer_by_hand(newer: Option<Release>) -> (Offer, Option<String>) {
    newer.map_or_else(up_to_date, |release| (Offer::ByHand(release), None))
}

fn up_to_date() -> (Offer, Option<String>) {
    (Offer::Nothing, Some("Trunk is up to date".into()))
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

    finish(&app, found, offer_to_install)
}

fn begin_discovery<R: Runtime>(app: &AppHandle<R>) -> Result<(Cancellation, Target), TrunkError> {
    let mut coordinator = UpdateState::of(app);
    let target = coordinator.target.ok_or_else(installation::unsupported)?;
    let cancel = start(&mut coordinator)?;
    coordinator.emit(app);
    drop(coordinator);

    Ok((cancel, target))
}

fn start(coordinator: &mut Coordinator) -> Result<Cancellation, TrunkError> {
    coordinator.leave_rest(|offer, cancellation| Stage::Checking {
        offer,
        cancellation,
    })
}

fn offer_to_install(held: Offer, newer: Option<Update>) -> (Offer, Option<String>) {
    if matches!(held, Offer::Downloaded(_)) {
        return (
            held,
            Some("The downloaded update is ready to install".into()),
        );
    }

    newer.map_or_else(up_to_date, |update| (Offer::Installable(update), None))
}

/// A check that failed keeps the offer it started with.
fn finish<R: Runtime, T>(
    app: &AppHandle<R>,
    found: Result<T, TrunkError>,
    offer: impl FnOnce(Offer, T) -> (Offer, Option<String>),
) -> Result<UpdateStatus, TrunkError> {
    let failure = found.as_ref().err().cloned();
    let mut coordinator = UpdateState::of(app);
    coordinator.settle(|held| match found {
        Ok(newer) => offer(held, newer),
        Err(error) => (held, Some(error.message)),
    });
    let snapshot = coordinator.emit(app);
    drop(coordinator);

    failure.map_or(Ok(snapshot), Err)
}

#[cfg(test)]
mod tests;
