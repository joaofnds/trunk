use std::cell::Cell;
use std::collections::BTreeSet;
use std::path::Path;

use git2::{AutotagOption, Config, FetchOptions, FetchPrune, ProxyOptions, Remote, Repository};

use super::configuration::validate_url;
use super::configured::Configured;
use super::credentials::credentials;
use super::http::{RemoteProxy, validate_http_headers, validate_http_proxy};
use super::ssh::{SshAddress, SshSettings, resolve_ssh};
use super::{fetch_error, unsupported};
use crate::error::TrunkError;

/// The remote to download from, once nothing about its address or its configuration needs
/// a manual fetch.
pub(super) struct Transport<'repo> {
    pub(super) remote: Remote<'repo>,
    pub(super) ssh: Option<SshSettings>,
    /// The remote is reached at an address its configuration does not spell, so it carries
    /// none of the configured refspecs.
    pub(super) readdressed: bool,
}

impl<'repo> Transport<'repo> {
    pub(super) fn open(
        repo: &'repo Repository,
        config: &Config,
        configured: &Configured<'_>,
        name: &str,
    ) -> Result<Self, TrunkError> {
        let url = configured.0.url().map_err(fetch_error)?;
        validate_http_headers(config, url)?;
        validate_http_proxy(config, &RemoteProxy::of(config, name), url)?;
        validate_url(repo, url)?;
        let ssh = SshAddress::parse(url)?
            .map(|address| resolve_ssh(config, &address))
            .transpose()?;

        let address = match &ssh {
            Some(ssh) => Some(ssh.url.clone()),
            None => local_address(repo, url)?,
        };
        let remote = match &address {
            Some(address) => unrewritten_remote(repo, address)?,
            None => repo.find_remote(name).map_err(fetch_error)?,
        };
        Ok(Self {
            remote,
            ssh,
            readdressed: address.is_some(),
        })
    }
}

fn local_address(repo: &Repository, url: &str) -> Result<Option<String>, TrunkError> {
    if url.contains("://") || !Path::new(url).is_relative() {
        return Ok(None);
    }

    let path = repo.workdir().unwrap_or_else(|| repo.path()).join(url);
    path.to_str()
        .map(|path| Some(path.to_owned()))
        .ok_or_else(|| unsupported("local remote path is not UTF-8"))
}

pub(super) fn unrewritten_remote<'repo>(
    repo: &'repo Repository,
    url: &str,
) -> Result<Remote<'repo>, TrunkError> {
    let remote = repo.remote_anonymous(url).map_err(fetch_error)?;
    if remote.url().map_err(fetch_error)? != url {
        return Err(unsupported("a chained URL rewrite requires a manual fetch"));
    }

    Ok(remote)
}

/// Every download of one fetch, which share credentials already tried and refused.
pub(super) struct Downloads<'a> {
    options: FetchOptions<'a>,
    refused_http_auth: &'a Cell<bool>,
}

impl<'a> Downloads<'a> {
    pub(super) fn new(ssh: Option<&'a SshSettings>, refused_http_auth: &'a Cell<bool>) -> Self {
        let mut proxy = ProxyOptions::new();
        proxy.auto();
        let mut options = FetchOptions::new();
        options
            .download_tags(AutotagOption::All)
            .prune(FetchPrune::On)
            .remote_callbacks(credentials(ssh, refused_http_auth))
            .proxy_options(proxy);
        Self {
            options,
            refused_http_auth,
        }
    }

    pub(super) fn route_through(&mut self, remote_proxy: &RemoteProxy<'_>) {
        let mut proxy = ProxyOptions::new();
        match remote_proxy {
            RemoteProxy::Through(url) => {
                proxy.url(url);
            }
            RemoteProxy::Disabled => {}
            RemoteProxy::Unset => {
                proxy.auto();
            }
        }
        self.options.proxy_options(proxy);
    }

    /// Fetches the remote's own refspecs when `specs` is empty.
    pub(super) fn fetch(
        &mut self,
        remote: &mut Remote<'_>,
        specs: &[String],
    ) -> Result<(), TrunkError> {
        remote
            .download(specs, Some(&mut self.options))
            .map_err(|error| {
                if self.refused_http_auth.get() {
                    unsupported("authenticated HTTP remotes require a manual fetch")
                } else {
                    fetch_error(error)
                }
            })
    }

    /// Leaves an anonymous remote with these refspecs alone. Its objects are already local,
    /// so libgit2 skips negotiation and the pack.
    pub(super) fn narrow_to(
        &mut self,
        remote: &mut Remote<'_>,
        specs: &BTreeSet<String>,
    ) -> Result<(), TrunkError> {
        self.options.download_tags(AutotagOption::None);
        self.fetch(remote, &Vec::from_iter(specs.iter().cloned()))
    }
}
