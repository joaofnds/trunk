mod explanations;

use std::collections::BTreeMap;
use std::sync::Mutex;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::oneshot;

use super::*;
use explanations::assert_says_why_without_the_address;

struct HttpFixture {
    url: String,
    stop: Option<oneshot::Sender<()>>,
    task: tokio::task::JoinHandle<()>,
}

impl HttpFixture {
    async fn serve(response: &'static [u8]) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!(
            "http://{}/private-test-token",
            listener.local_addr().unwrap()
        );
        let (stop, mut stopped) = oneshot::channel();
        let task = tokio::spawn(async move {
            let (mut stream, _) = tokio::select! {
                accepted = listener.accept() => accepted.unwrap(),
                _ = &mut stopped => return,
            };
            let mut request = [0; 1024];
            assert!(stream.read(&mut request).await.unwrap() > 0);
            stream.write_all(response).await.unwrap();
            let _ = stopped.await;
        });

        Self {
            url,
            stop: Some(stop),
            task,
        }
    }

    async fn response(&self) -> Response {
        let _ = rustls::crypto::ring::default_provider().install_default();
        Client::builder()
            .no_proxy()
            .build()
            .unwrap()
            .get(&self.url)
            .send()
            .await
            .unwrap()
    }

    async fn close(mut self) {
        self.stop.take().unwrap().send(()).unwrap();
        self.task.await.unwrap();
    }
}

#[derive(Default)]
struct FakeNetwork {
    resolutions: BTreeMap<String, Vec<SocketAddr>>,
    routes: BTreeMap<String, String>,
    connections: Mutex<Vec<(String, Vec<SocketAddr>)>>,
}

impl FakeNetwork {
    fn resolve_host(&mut self, host: &str, address: &str) {
        self.resolutions
            .insert(host.into(), vec![address.parse().unwrap()]);
    }

    fn serve_url(&mut self, url: &str, fixture: &HttpFixture) {
        self.routes.insert(url.into(), fixture.url.clone());
    }
}

impl Network for FakeNetwork {
    fn resolve(
        &self,
        host: &str,
    ) -> impl Future<Output = Result<Vec<SocketAddr>, TrunkError>> + Send {
        std::future::ready(
            self.resolutions
                .get(host)
                .cloned()
                .ok_or_else(|| undelivered("Unknown fixture host")),
        )
    }

    async fn get(&self, url: &Url, addresses: &[SocketAddr]) -> Result<Response, TrunkError> {
        self.connections
            .lock()
            .unwrap()
            .push((url.to_string(), addresses.to_vec()));
        let destination = self
            .routes
            .get(url.as_str())
            .ok_or_else(|| undelivered("Unknown fixture route"))?;
        Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap()
            .get(destination)
            .send()
            .await
            .map_err(|_| undelivered("Fixture connection failed"))
    }
}

#[tokio::test]
async fn release_metadata_uses_the_fixed_public_api() {
    let fixture = HttpFixture::serve(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}").await;
    let mut network = FakeNetwork::default();
    network.resolve_host("api.github.com", "140.82.116.3:443");
    network.serve_url(
        "https://api.github.com/repos/joaofnds/trunk/releases/latest",
        &fixture,
    );

    let result = github_release(&network).await;

    assert_eq!(result, Ok(b"{}".to_vec()));
    assert_eq!(
        network.connections.lock().unwrap()[0].0,
        "https://api.github.com/repos/joaofnds/trunk/releases/latest"
    );
    assert!(validate_url(GITHUB_RELEASE).is_err());
    fixture.close().await;
}

#[tokio::test]
async fn release_metadata_rejects_private_dns_answers() {
    let mut network = FakeNetwork::default();
    network.resolve_host("api.github.com", "127.0.0.1:443");

    let result = github_release(&network).await;

    assert_eq!(
        result,
        Err(untrusted("Update service resolved to a non-public address"))
    );
    assert!(network.connections.lock().unwrap().is_empty());
}

#[tokio::test]
async fn release_metadata_does_not_follow_redirects() {
    let fixture = HttpFixture::serve(
        b"HTTP/1.1 302 Found\r\nLocation: https://example.com/\r\nContent-Length: 0\r\n\r\n",
    )
    .await;
    let mut network = FakeNetwork::default();
    network.resolve_host("api.github.com", "140.82.116.3:443");
    network.serve_url(GITHUB_RELEASE, &fixture);

    let result = github_release(&network).await;

    assert_eq!(
        result,
        Err(undelivered(
            "Update service returned an unsuccessful response"
        ))
    );
    assert_eq!(network.connections.lock().unwrap().len(), 1);
    fixture.close().await;
}

const FEED: &str = "https://github.com/joaofnds/trunk/releases/latest/download/latest.json";
const ASSET: &str = "https://release-assets.githubusercontent.com/package";

#[tokio::test]
async fn download_follows_a_valid_redirect_with_each_hosts_resolved_addresses() {
    let first = HttpFixture::serve(b"HTTP/1.1 302 Found\r\nLocation: https://release-assets.githubusercontent.com/package\r\nContent-Length: 0\r\n\r\n").await;
    let second = HttpFixture::serve(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello").await;
    let mut network = FakeNetwork::default();
    network.resolve_host("github.com", "140.82.116.3:443");
    network.resolve_host(
        "release-assets.githubusercontent.com",
        "185.199.108.133:443",
    );
    network.serve_url(FEED, &first);
    network.serve_url(ASSET, &second);

    let result = download(FEED, 5, &|_, _| {}, &network).await;

    assert_eq!(result, Ok(b"hello".to_vec()));
    assert_eq!(
        *network.connections.lock().unwrap(),
        vec![
            (FEED.into(), vec!["140.82.116.3:443".parse().unwrap()]),
            (ASSET.into(), vec!["185.199.108.133:443".parse().unwrap()]),
        ]
    );
    first.close().await;
    second.close().await;
}

#[tokio::test]
async fn download_rejects_an_insecure_redirect_before_connecting_again() {
    let first = HttpFixture::serve(b"HTTP/1.1 302 Found\r\nLocation: http://release-assets.githubusercontent.com/package\r\nContent-Length: 0\r\n\r\n").await;
    let second = HttpFixture::serve(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello").await;
    let mut network = FakeNetwork::default();
    network.resolve_host("github.com", "140.82.116.3:443");
    network.resolve_host(
        "release-assets.githubusercontent.com",
        "185.199.108.133:443",
    );
    network.serve_url(FEED, &first);
    network.serve_url(
        "http://release-assets.githubusercontent.com/package",
        &second,
    );

    let result = download(FEED, 5, &|_, _| {}, &network).await;

    assert_eq!(
        result,
        Err(untrusted(
            "Update URL is outside the trusted release service"
        ))
    );
    assert_eq!(network.connections.lock().unwrap().len(), 1);
    first.close().await;
    second.close().await;
}

#[tokio::test]
async fn download_rejects_private_dns_answers_on_the_redirected_host() {
    let first = HttpFixture::serve(b"HTTP/1.1 302 Found\r\nLocation: https://release-assets.githubusercontent.com/package\r\nContent-Length: 0\r\n\r\n").await;
    let second = HttpFixture::serve(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello").await;
    let mut network = FakeNetwork::default();
    network.resolve_host("github.com", "140.82.116.3:443");
    network.resolve_host("release-assets.githubusercontent.com", "127.0.0.1:443");
    network.serve_url(FEED, &first);
    network.serve_url(ASSET, &second);

    let result = download(FEED, 5, &|_, _| {}, &network).await;

    assert_eq!(
        result,
        Err(untrusted("Update service resolved to a non-public address"))
    );
    assert_eq!(network.connections.lock().unwrap().len(), 1);
    first.close().await;
    second.close().await;
}

#[tokio::test]
async fn body_reader_reports_progress_and_returns_exact_bytes() {
    let fixture = HttpFixture::serve(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello").await;
    let progress = Mutex::new(Vec::new());

    let result = read_body(fixture.response().await, 5, &|read, total| {
        progress.lock().unwrap().push((read, total));
    })
    .await;

    assert_eq!(result.unwrap(), b"hello");
    let observed = progress.into_inner().unwrap();
    assert_eq!(observed.first(), Some(&(0, Some(5))));
    assert_eq!(observed.last(), Some(&(5, Some(5))));
    fixture.close().await;
}

#[tokio::test]
async fn oversized_content_length_fails_before_waiting_for_body() {
    let fixture = HttpFixture::serve(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\n").await;

    let result = read_body(fixture.response().await, 5, &|_, _| {}).await;

    assert_eq!(
        result,
        Err(untrusted("Update download exceeds its size limit"))
    );
    fixture.close().await;
}

#[tokio::test]
async fn chunked_body_cannot_exceed_the_limit_without_content_length() {
    let fixture = HttpFixture::serve(
        b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n3\r\ndef\r\n0\r\n\r\n",
    )
    .await;

    let result = read_body(fixture.response().await, 5, &|_, _| {}).await;

    assert_eq!(
        result,
        Err(untrusted("Update download exceeds its size limit"))
    );
    fixture.close().await;
}

#[tokio::test]
async fn failed_http_status_hides_urls_and_private_tokens() {
    let fixture = HttpFixture::serve(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n").await;

    let result = read_body(fixture.response().await, 5, &|_, _| {}).await;

    assert_eq!(
        result,
        Err(undelivered(
            "Update service returned an unsuccessful response"
        ))
    );
    fixture.close().await;
}

#[tokio::test]
async fn cancellation_releases_a_stalled_response() {
    let fixture = HttpFixture::serve(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\n").await;
    let response = fixture.response().await;
    let cancellation = Cancellation::default();
    let pending = bounded(
        read_body(response, 5, &|_, _| {}),
        cancellation.clone(),
        Duration::from_secs(30),
    );

    let (result, ()) = tokio::join!(pending, async {
        cancellation.cancel();
    });

    assert_eq!(result, Err(cancelled()));
    fixture.close().await;
}

#[tokio::test]
async fn cancellation_wins_when_the_operation_completes_in_the_same_poll() {
    let cancellation = Cancellation::default();
    let operation = async {
        cancellation.cancel();
        Ok(())
    };

    let result = bounded(operation, cancellation.clone(), Duration::from_secs(30)).await;

    assert_eq!(result, Err(cancelled()));
}

#[tokio::test]
async fn a_truncated_body_says_why_without_the_address() {
    let fixture = HttpFixture::serve(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nshort").await;
    let response = fixture.response().await;
    fixture.close().await;

    let interrupted = read_body(response, 10, &|_, _| {}).await.unwrap_err();

    assert_says_why_without_the_address(&interrupted, "Update download was interrupted");
}

#[tokio::test]
async fn a_refused_connection_says_why_without_the_address() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let closed = listener.local_addr().unwrap();
    drop(listener);
    let url = Url::parse("https://github.com/private-test-token").unwrap();
    let _ = rustls::crypto::ring::default_provider().install_default();

    let refused = ReleaseNetwork.get(&url, &[closed]).await.unwrap_err();

    assert_says_why_without_the_address(&refused, "Could not connect to the update service");
}

#[tokio::test]
async fn cancellation_before_registration_is_not_lost() {
    let cancellation = Cancellation::default();
    cancellation.cancel();

    let result = fetch(
        "https://github.com/joaofnds/trunk/releases/latest/download/latest.json",
        METADATA,
        cancellation,
        |_, _| {},
    )
    .await;

    assert_eq!(result, Err(cancelled()));
}

#[tokio::test(start_paused = true)]
async fn total_budget_includes_an_operation_that_never_returns() {
    let operation = std::future::pending::<Result<(), TrunkError>>();
    let cancellation = Cancellation::default();

    let result = bounded(operation, cancellation, Duration::from_secs(30)).await;

    assert_eq!(result, Err(undelivered("Update download timed out")));
}

#[test]
fn official_release_urls_are_admitted() {
    assert!(
        validate_url("https://github.com/joaofnds/trunk/releases/latest/download/latest.json")
            .is_ok()
    );
    assert!(
        validate_url(
            "https://release-assets.githubusercontent.com/release-asset/123/package?token=secret"
        )
        .is_ok()
    );
    assert!(
        validate_url(
            "https://objects.githubusercontent.com/release-asset/123/package?token=secret"
        )
        .is_ok()
    );
}

#[test]
fn insecure_redirect_destinations_are_rejected() {
    assert!(validate_url("http://github.com/joaofnds/trunk/releases/download/v1/a").is_err());
}

#[test]
fn unrelated_repository_urls_are_rejected() {
    assert!(validate_url("https://github.com/attacker/repo/releases/download/v1/a").is_err());
}

#[test]
fn credential_bearing_urls_are_rejected() {
    assert!(
        validate_url("https://user:password@github.com/joaofnds/trunk/releases/download/v1/a")
            .is_err()
    );
}

#[test]
fn non_https_ports_are_rejected() {
    assert!(validate_url("https://github.com:8443/joaofnds/trunk/releases/download/v1/a").is_err());
}

#[test]
fn fragments_are_rejected() {
    assert!(
        validate_url("https://github.com/joaofnds/trunk/releases/download/v1/a#token").is_err()
    );
}

#[test]
fn literal_private_addresses_are_rejected() {
    assert!(validate_url("https://127.0.0.1/joaofnds/trunk/releases/download/v1/a").is_err());
}

#[test]
fn private_ipv4_resolution_is_rejected() {
    assert!(!public_address("10.0.0.1".parse().unwrap()));
}

#[test]
fn shared_ipv4_resolution_is_rejected() {
    assert!(!public_address("100.64.0.1".parse().unwrap()));
}

#[test]
fn link_local_ipv4_resolution_is_rejected() {
    assert!(!public_address("169.254.169.254".parse().unwrap()));
}

#[test]
fn private_ipv6_resolution_is_rejected() {
    assert!(!public_address("fd00::1".parse().unwrap()));
}

#[test]
fn ipv4_mapped_ipv6_resolution_is_rejected() {
    assert!(!public_address("::ffff:127.0.0.1".parse().unwrap()));
}

#[test]
fn public_resolution_is_admitted() {
    assert!(public_address("140.82.116.3".parse().unwrap()));
    assert!(public_address("2606:50c0:8000::154".parse().unwrap()));
}
