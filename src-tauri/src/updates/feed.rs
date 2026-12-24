use serde_json::Value;
use tauri::{AppHandle, Runtime};
use tauri_plugin_updater::{Update, Updater, UpdaterBuilder, UpdaterExt};
use trunk_git::error::{Code, TrunkError};
use trunk_update_release::{MAX_ARTIFACT_BYTES, MAX_MANIFEST_BYTES, TargetPolicy, TargetRegistry};

use super::{
    installation,
    network::{self, Cancellation},
};

const FEED: &str = "https://github.com/joaofnds/trunk/releases/latest/download/latest.json";

#[derive(Clone)]
pub(super) struct Candidate {
    pub(super) update: Update,
    pub(super) artifact: Artifact,
}

#[derive(Clone)]
pub(super) struct Artifact {
    pub(super) hash: String,
    pub(super) size: u64,
}

pub(super) fn installed_policies() -> Result<TargetRegistry, TrunkError> {
    TargetRegistry::parse(include_str!("../../updater-targets.json"))
        .map_err(|_| untrusted("The installed update policy is invalid"))
}

pub(super) async fn discover<R: Runtime>(
    app: &AppHandle<R>,
    target: &str,
    cancel: Cancellation,
) -> Result<Option<Candidate>, TrunkError> {
    let bytes = network::fetch(FEED, MAX_MANIFEST_BYTES, cancel, |_, _| {}).await?;
    let raw: Value = serde_json::from_slice(&bytes)
        .map_err(|_| untrusted("The update feed is not valid JSON"))?;
    let registry = installed_policies()?;
    let policy = registry
        .targets
        .get(target)
        .ok_or_else(installation::unsupported)?;
    let artifact = artifact(&raw, target, policy)?;
    let update = configured_updater(app, target, policy)?
        .restore_update(raw)
        .map_err(|_| untrusted("The update feed is invalid for this installation"))?;

    Ok(update.map(|update| Candidate { update, artifact }))
}

fn artifact(raw: &Value, target: &str, policy: &TargetPolicy) -> Result<Artifact, TrunkError> {
    let fail = || untrusted("The release metadata does not match the installed update policy");
    let version = raw["version"].as_str().ok_or_else(fail)?;
    let parsed = semver::Version::parse(version).map_err(|_| fail())?;
    let artifact = &raw["platforms"][target];
    let hash = artifact["sha256"].as_str().ok_or_else(fail)?;
    let size = artifact["size"].as_u64().ok_or_else(fail)?;
    let url = artifact["url"].as_str().ok_or_else(fail)?;
    let prefix = format!("https://github.com/joaofnds/trunk/releases/download/v{version}/");
    let filename = url.strip_prefix(&prefix).ok_or_else(fail)?;
    if !parsed.pre.is_empty()
        || !parsed.build.is_empty()
        || parsed.to_string() != version
        || artifact["minimumOsVersion"].as_str() != Some(policy.minimum_os_version.as_str())
        || size == 0
        || size > MAX_ARTIFACT_BYTES
        || hash.len() != 64
        || !hash.bytes().all(|byte| byte.is_ascii_hexdigit())
        || filename.is_empty()
        || !filename
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
    {
        return Err(fail());
    }

    Ok(Artifact {
        hash: hash.to_owned(),
        size,
    })
}

pub(super) fn configured_updater<R: Runtime>(
    app: &AppHandle<R>,
    target: &str,
    policy: &TargetPolicy,
) -> Result<Updater, TrunkError> {
    app.updater_builder()
        .target(target)
        .pubkey(&policy.public_key)
        .endpoints(vec![FEED.parse().expect("static release URL")])
        .and_then(UpdaterBuilder::build)
        .map_err(|_| untrusted("Could not initialize the updater"))
}

pub(super) fn untrusted(message: &str) -> TrunkError {
    TrunkError::new(Code::UpdateUntrusted, message)
}

#[cfg(test)]
mod tests;
