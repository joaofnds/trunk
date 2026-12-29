use std::collections::BTreeMap;
use std::future::Future;
use std::net::SocketAddr;
use std::sync::Mutex;

use reqwest::{Client, Response, Url};
use trunk_git::error::TrunkError;

use super::http_fixture::HttpFixture;
use crate::updates::network::{Network, undelivered};

#[derive(Default)]
pub(super) struct FakeNetwork {
    resolutions: BTreeMap<String, Vec<SocketAddr>>,
    routes: BTreeMap<String, String>,
    pub(super) connections: Mutex<Vec<(String, Vec<SocketAddr>)>>,
}

impl FakeNetwork {
    pub(super) fn resolve_host(&mut self, host: &str, address: &str) {
        self.resolutions
            .insert(host.into(), vec![address.parse().unwrap()]);
    }

    pub(super) fn serve_url(&mut self, url: &str, fixture: &HttpFixture) {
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
            .map_err(|error| undelivered(format!("Fixture connection failed: {error}")))
    }
}
