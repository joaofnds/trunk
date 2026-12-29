use serde_json::Value;
use tauri::{AppHandle, Runtime};
use tauri_plugin_updater::{Update, Updater, UpdaterBuilder, UpdaterExt};
use trunk_git::error::TrunkError;
use trunk_update_release::{Target, signed_for};

use super::cancellation::Cancellation;
#[cfg(target_os = "macos")]
use super::mac_os;
use super::network::{self, METADATA, untrusted};

const FEED: &str = "https://github.com/joaofnds/trunk/releases/latest/download/latest.json";

pub(super) fn targets() -> Vec<Target> {
    serde_json::from_str(include_str!("../../updater-targets.json"))
        .expect("a test reads the same file")
}

pub(super) async fn discover<R: Runtime>(
    app: &AppHandle<R>,
    target: Target,
    cancel: Cancellation,
) -> Result<Option<Update>, TrunkError> {
    let bytes = network::fetch(FEED, METADATA, cancel, |_, _| {}).await?;

    offered(app, target, &bytes)
}

pub(super) fn offered<R: Runtime>(
    app: &AppHandle<R>,
    target: Target,
    feed: &[u8],
) -> Result<Option<Update>, TrunkError> {
    let feed: Value = serde_json::from_slice(feed)
        .map_err(|error| untrusted(format!("The update feed is not valid JSON: {error}")))?;

    let update = updater(app, target)?
        .restore_update(feed)
        .map_err(|error| {
            untrusted(format!(
                "The update feed is invalid for this installation: {error}"
            ))
        })?;
    #[cfg(target_os = "macos")]
    if let Some(update) = &update {
        mac_os::refuse_unsupported(update, mac_os::running())?;
    }

    Ok(update)
}

fn updater<R: Runtime>(app: &AppHandle<R>, target: Target) -> Result<Updater, TrunkError> {
    app.updater_builder()
        .target(target.name())
        .endpoints(vec![FEED.parse().expect("static release URL")])
        .and_then(UpdaterBuilder::build)
        .map_err(|error| untrusted(format!("Could not initialize the updater: {error}")))
}

const NOT_SIGNED: &str = "The update is not signed for this copy of Trunk";

pub(super) fn verify(update: &Update, bytes: &[u8]) -> Result<(), TrunkError> {
    update
        .verify(bytes)
        .map_err(|error| untrusted(format!("{NOT_SIGNED}: {error}")))?;

    let target = Target::try_from(update.target.clone()).expect("the updater was built for one");
    let version = update
        .version
        .parse()
        .expect("the updater wrote it from a version");
    if !signed_for(&update.signature, target, &version) {
        return Err(untrusted(NOT_SIGNED));
    }

    Ok(())
}

#[cfg(test)]
mod tests;
