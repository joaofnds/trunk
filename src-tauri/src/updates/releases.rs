use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use serde::Deserialize;
use trunk_git::error::TrunkError;
use trunk_update_release::stable_version;

use super::network::{self, untrusted};

const LONGEST_NOTES: usize = 4096;

type ReleaseFuture = Pin<Box<dyn Future<Output = Result<Vec<u8>, TrunkError>> + Send>>;

#[derive(Clone)]
pub struct ReleaseSource(Arc<dyn Fn() -> ReleaseFuture + Send + Sync>);

impl ReleaseSource {
    pub fn new<F, Fut>(fetch: F) -> Self
    where
        F: Fn() -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Vec<u8>, TrunkError>> + Send + 'static,
    {
        Self(Arc::new(move || Box::pin(fetch())))
    }

    pub(super) fn latest(&self) -> ReleaseFuture {
        (self.0)()
    }
}

impl Default for ReleaseSource {
    fn default() -> Self {
        Self::new(network::github_latest)
    }
}

#[derive(Clone)]
pub(super) struct Release {
    pub(super) version: String,
    pub(super) notes: Option<String>,
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    body: Option<String>,
}

pub(super) fn newer(bytes: &[u8], current: &str) -> Result<Option<Release>, TrunkError> {
    let release: GithubRelease =
        serde_json::from_slice(bytes).map_err(|error| invalid(&error.to_string()))?;
    let tag = release
        .tag_name
        .strip_prefix('v')
        .ok_or_else(|| invalid("its tag does not start with v"))?;
    let version = stable_version(tag).map_err(|error| invalid(&error.to_string()))?;
    if release.draft || release.prerelease {
        return Err(invalid("it is not a finished release"));
    }

    let installed = semver::Version::parse(current)
        .map_err(|error| untrusted(format!("The installed Trunk version is invalid: {error}")))?;
    if version.cmp_precedence(&installed).is_le() {
        return Ok(None);
    }

    Ok(Some(Release {
        version: version.to_string(),
        notes: release.body.as_deref().map(shown_notes),
    }))
}

fn invalid(why: &str) -> TrunkError {
    untrusted(format!("GitHub returned invalid release metadata: {why}"))
}

pub(super) fn shown_notes(body: &str) -> String {
    body.chars().take(LONGEST_NOTES).collect()
}

#[cfg(test)]
mod tests;
