use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use serde::Deserialize;
use trunk_git::error::TrunkError;

use super::{feed::untrusted, network};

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
    let invalid = || untrusted("GitHub returned invalid release metadata");
    let release: GithubRelease = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    let tag = release.tag_name.strip_prefix('v').ok_or_else(invalid)?;
    let version = semver::Version::parse(tag).map_err(|_| invalid())?;
    if version.to_string() != tag || !version.pre.is_empty() || !version.build.is_empty() {
        return Err(invalid());
    }

    if release.draft || release.prerelease {
        return Err(invalid());
    }

    let installed = semver::Version::parse(current)
        .map_err(|_| untrusted("The installed Trunk version is invalid"))?;
    if version.cmp_precedence(&installed).is_le() {
        return Ok(None);
    }

    Ok(Some(Release {
        version: version.to_string(),
        notes: release.body.as_deref().map(shown_notes),
    }))
}

pub(super) fn shown_notes(body: &str) -> String {
    body.chars().take(4096).collect()
}

#[cfg(test)]
mod tests;
