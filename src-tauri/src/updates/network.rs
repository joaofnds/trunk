mod public_address;
mod release_url;

use std::error::Error;
use std::future::Future;
use std::net::SocketAddr;
use std::time::Duration;

use reqwest::{Client, Response, Url};
use trunk_git::error::{Code, TrunkError};
use trunk_git::widen;

use super::cancellation::Cancellation;
use public_address::is_public;
use release_url::release_url;

const HTTPS_PORT: u16 = 443;
const MOST_ADDRESSES: usize = 32;

pub(super) struct Bounds {
    pub(super) bytes: usize,
    pub(super) time: Duration,
}

pub(super) const METADATA: Bounds = Bounds {
    bytes: 256 * 1024,
    time: Duration::from_secs(30),
};

pub(super) async fn fetch(
    url: &str,
    bounds: Bounds,
    cancel: Cancellation,
    progress: impl Fn(u64, Option<u64>) + Send + Sync,
) -> Result<Vec<u8>, TrunkError> {
    bounded(
        download(url, bounds.bytes, &progress, &ReleaseNetwork),
        cancel,
        bounds.time,
    )
    .await
}

const GITHUB_RELEASE: &str = "https://api.github.com/repos/joaofnds/trunk/releases/latest";

pub(super) async fn latest_release(
    source: &super::ReleaseSource,
    cancel: Cancellation,
) -> Result<Vec<u8>, TrunkError> {
    bounded(source.latest(), cancel, METADATA.time).await
}

pub(super) async fn github_latest() -> Result<Vec<u8>, TrunkError> {
    github_release(&ReleaseNetwork).await
}

async fn github_release(network: &impl Network) -> Result<Vec<u8>, TrunkError> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let url = Url::parse(GITHUB_RELEASE).expect("static GitHub API URL");
    let addresses = resolve_public(network, "api.github.com").await?;

    let response = network.get(&url, &addresses).await?;

    read_body(response, METADATA.bytes, &|_, _| {}).await
}

async fn bounded<T: Send>(
    operation: impl Future<Output = Result<T, TrunkError>> + Send,
    cancel: Cancellation,
    duration: Duration,
) -> Result<T, TrunkError> {
    tokio::select! {
        biased;
        () = cancel.cancelled() => Err(cancelled()),
        result = tokio::time::timeout(duration, operation) => {
            if cancel.is_cancelled() {
                return Err(cancelled());
            }

            result.unwrap_or_else(|_elapsed| Err(undelivered("Update download timed out")))
        }
    }
}

const MAX_REDIRECTS: usize = 5;

async fn download(
    url: &str,
    limit: usize,
    progress: &(impl Fn(u64, Option<u64>) + Send + Sync),
    network: &impl Network,
) -> Result<Vec<u8>, TrunkError> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let mut url = release_url(url)?;
    for _ in 0..=MAX_REDIRECTS {
        let host = url
            .host_str()
            .ok_or_else(|| untrusted("Invalid update host"))?;
        let addresses = resolve_public(network, host).await?;

        let response = network.get(&url, &addresses).await?;
        if response.status().is_redirection() {
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .ok_or_else(|| untrusted("Update service returned an invalid redirect"))?;
            let destination = url.join(location).map_err(|error| {
                untrusted(format!(
                    "Update service returned an invalid redirect: {error}"
                ))
            })?;
            url = release_url(destination.as_str())?;
        } else {
            return read_body(response, limit, progress).await;
        }
    }

    Err(untrusted("Update service redirected too many times"))
}

async fn resolve_public(network: &impl Network, host: &str) -> Result<Vec<SocketAddr>, TrunkError> {
    let addresses = network.resolve(host).await?;
    if addresses.is_empty()
        || addresses.len() > MOST_ADDRESSES
        || addresses.iter().any(|address| !is_public(address.ip()))
    {
        return Err(untrusted("Update service resolved to a non-public address"));
    }

    Ok(addresses)
}

trait Network: Sync {
    fn resolve(
        &self,
        host: &str,
    ) -> impl Future<Output = Result<Vec<SocketAddr>, TrunkError>> + Send;
    fn get(
        &self,
        url: &Url,
        addresses: &[SocketAddr],
    ) -> impl Future<Output = Result<Response, TrunkError>> + Send;
}

struct ReleaseNetwork;

impl Network for ReleaseNetwork {
    async fn resolve(&self, host: &str) -> Result<Vec<SocketAddr>, TrunkError> {
        tokio::net::lookup_host((host, HTTPS_PORT))
            .await
            .map(Iterator::collect)
            .map_err(|error| undelivered(format!("Could not resolve the update service: {error}")))
    }

    async fn get(&self, url: &Url, addresses: &[SocketAddr]) -> Result<Response, TrunkError> {
        let host = url
            .host_str()
            .ok_or_else(|| untrusted("Invalid update host"))?;
        let client = Client::builder()
            .no_proxy()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .resolve_to_addrs(host, addresses)
            .build()
            .map_err(|error| interrupted("Could not initialize the update connection", &error))?;

        client
            .get(url.clone())
            .header("Accept-Encoding", "identity")
            .header("User-Agent", concat!("Trunk/", env!("CARGO_PKG_VERSION")))
            .send()
            .await
            .map_err(|error| interrupted("Could not connect to the update service", &error))
    }
}

async fn read_body(
    mut response: Response,
    limit: usize,
    progress: &(impl Fn(u64, Option<u64>) + Send + Sync),
) -> Result<Vec<u8>, TrunkError> {
    if !response.status().is_success() {
        return Err(undelivered(
            "Update service returned an unsuccessful response",
        ));
    }

    let total = response.content_length();
    if total.is_some_and(|length| length > widen::size(limit)) {
        return Err(untrusted("Update download exceeds its size limit"));
    }

    let mut bytes = Vec::new();
    progress(0, total);
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| interrupted("Update download was interrupted", &error))?
    {
        if chunk.len() > limit.saturating_sub(bytes.len()) {
            return Err(untrusted("Update download exceeds its size limit"));
        }

        bytes.try_reserve(chunk.len()).map_err(|error| {
            undelivered(format!("Could not allocate the update buffer: {error}"))
        })?;
        bytes.extend_from_slice(&chunk);
        progress(widen::size(bytes.len()), total);
    }

    Ok(bytes)
}

fn cancelled() -> TrunkError {
    TrunkError::new(Code::UpdateCancelled, "Update download cancelled")
}

/// Names the innermost cause alone, since the ones above it print the signed address.
fn interrupted(what: &str, error: &reqwest::Error) -> TrunkError {
    let mut why: &dyn Error = error;
    while let Some(cause) = why.source() {
        why = cause;
    }

    undelivered(format!("{what}: {why}"))
}

pub(super) fn untrusted(message: impl Into<String>) -> TrunkError {
    TrunkError::new(Code::UpdateUntrusted, message)
}

fn undelivered(message: impl Into<String>) -> TrunkError {
    TrunkError::new(Code::UpdateUndelivered, message)
}

#[cfg(test)]
mod tests;
