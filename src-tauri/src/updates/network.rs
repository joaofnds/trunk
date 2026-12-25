use std::error::Error;
use std::future::Future;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use reqwest::{Client, Response, Url};
use tokio::sync::Notify;
use trunk_git::error::{Code, TrunkError};
use trunk_update_release::MAX_MANIFEST_BYTES;

use super::feed::untrusted;

#[derive(Clone, Default)]
pub(super) struct Cancellation(Arc<CancellationState>);

#[derive(Default)]
struct CancellationState {
    cancelled: AtomicBool,
    wake: Notify,
}

impl Cancellation {
    pub(super) fn cancel(&self) {
        self.0.cancelled.store(true, Ordering::Release);
        self.0.wake.notify_waiters();
    }

    pub(super) async fn cancelled(&self) {
        loop {
            let notified = self.0.wake.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if self.0.cancelled.load(Ordering::Acquire) {
                return;
            }

            notified.await;
        }
    }
}

/// How large an answer may be and how long it may take to arrive.
pub(super) struct Bounds {
    pub(super) bytes: usize,
    pub(super) time: Duration,
}

pub(super) const METADATA: Bounds = Bounds {
    bytes: MAX_MANIFEST_BYTES,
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
            if cancel.0.cancelled.load(Ordering::Acquire) {
                Err(cancelled())
            } else {
                result.map_err(|_| undelivered("Update download timed out"))?
            }
        }
    }
}

async fn download(
    url: &str,
    limit: usize,
    progress: &(impl Fn(u64, Option<u64>) + Send + Sync),
    network: &impl Network,
) -> Result<Vec<u8>, TrunkError> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let mut url = validate_url(url)?;
    for redirects in 0..=5 {
        let host = url
            .host_str()
            .ok_or_else(|| untrusted("Invalid update host"))?;
        let addresses = resolve_public(network, host).await?;

        let response = network.get(&url, &addresses).await?;
        if response.status().is_redirection() {
            if redirects == 5 {
                return Err(untrusted("Update service redirected too many times"));
            }

            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .ok_or_else(|| untrusted("Update service returned an invalid redirect"))?;
            let destination = url
                .join(location)
                .map_err(|_| untrusted("Update service returned an invalid redirect"))?;
            url = validate_url(destination.as_str())?;
        } else {
            return read_body(response, limit, progress).await;
        }
    }

    Err(untrusted("Update service redirected too many times"))
}

async fn resolve_public(network: &impl Network, host: &str) -> Result<Vec<SocketAddr>, TrunkError> {
    let addresses = network.resolve(host).await?;
    if addresses.is_empty()
        || addresses.len() > 32
        || addresses
            .iter()
            .any(|address| !public_address(address.ip()))
    {
        return Err(untrusted("Update service resolved to a non-public address"));
    }

    Ok(addresses)
}

fn validate_url(value: &str) -> Result<Url, TrunkError> {
    let url = Url::parse(value).map_err(|_| untrusted("Invalid update URL"))?;
    let allowed_host = matches!(
        url.host_str(),
        Some(
            "github.com" | "release-assets.githubusercontent.com" | "objects.githubusercontent.com"
        )
    );
    if url.scheme() != "https"
        || !allowed_host
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || url.port_or_known_default() != Some(443)
    {
        return Err(untrusted(
            "Update URL is outside the trusted release service",
        ));
    }
    if url.host_str() == Some("github.com") && !url.path().starts_with("/joaofnds/trunk/releases/")
    {
        return Err(untrusted(
            "Update URL is outside the trusted release repository",
        ));
    }

    Ok(url)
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
        tokio::net::lookup_host((host, 443))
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

fn public_address(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => public_ipv4(address),
        IpAddr::V6(address) => public_ipv6(address),
    }
}

fn public_ipv4(address: Ipv4Addr) -> bool {
    let [a, b, c, _] = address.octets();
    !(a == 0
        || a == 10
        || a == 127
        || a >= 224
        || (a == 100 && (64..=127).contains(&b))
        || (a == 169 && b == 254)
        || (a == 172 && (16..=31).contains(&b))
        || (a == 192 && ((b == 0 && (c == 0 || c == 2)) || b == 168 || (b == 88 && c == 99)))
        || (a == 198 && (b == 18 || b == 19 || (b == 51 && c == 100)))
        || (a == 203 && b == 0 && c == 113))
}

const fn public_ipv6(address: Ipv6Addr) -> bool {
    let [a, b, ..] = address.segments();
    (a & 0xe000) == 0x2000
        && !(a == 0x2001 && (b <= 0x01ff || b == 0x0db8))
        && a != 0x2002
        && !(a == 0x3fff && b <= 0x0fff)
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
    if total.is_some_and(|length| length > limit as u64) {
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
        progress(bytes.len() as u64, total);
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

fn undelivered(message: impl Into<String>) -> TrunkError {
    TrunkError::new(Code::UpdateUndelivered, message)
}

#[cfg(test)]
mod tests;
