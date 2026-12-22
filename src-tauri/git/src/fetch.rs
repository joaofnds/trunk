//! Noninteractive native fetching and Git ref/metadata safety checks.
//! The caller runs this blocking transport in an isolated process with a deadline.

mod configuration;
mod credentials;
mod destinations;
mod fetch_head;
mod http;
mod ref_updates;
mod ssh;

use std::cell::Cell;
use std::path::{Path, PathBuf};

use crate::error::TrunkError;
use configuration::{validate_configuration, validate_url};
use credentials::credentials;
use destinations::reject_checked_out_destinations;
use fetch_head::{
    append_fetch_head, fetch_head_prefix, metadata_error, normalize_fetch_head_merge,
};
use git2::{
    AutotagOption, Direction, FetchOptions, FetchPrune, ProxyOptions, RemoteUpdateFlags, Repository,
};
use http::{RemoteProxy, validate_http_headers, validate_http_proxy};
use ref_updates::{effective_refspecs, prune_guarded, record_remote_head, ref_updates};
use serde::{Deserialize, Serialize};
use ssh::{SshAddress, resolve_ssh};

#[derive(Debug, Deserialize, Serialize)]
pub struct FetchRequest {
    pub path: String,
    pub remote: String,
    pub append_fetch_head: bool,
}

/// Configured remotes included by an all-remotes fetch.
///
/// # Errors
/// Returns a repository or configuration read error.
pub fn applicable_remotes(repo: &Repository) -> Result<Vec<String>, TrunkError> {
    let config = repo.config()?;
    let mut names = Vec::new();
    for name in &repo.remotes()? {
        if let Some(name) = name?
            && !config
                .get_bool(&format!("remote.{name}.skipFetchAll"))
                .unwrap_or(false)
        {
            names.push(name.to_owned());
        }
    }
    Ok(names)
}

/// Repository state and configuration needed before reserving an automatic fetch.
pub struct FetchPreflight {
    pub common: String,
    pub fetch_head: PathBuf,
    pub remotes: Vec<(String, Vec<String>)>,
    pub clean: bool,
}

/// Read applicable remotes and their effective configuration fingerprints.
///
/// # Errors
/// Returns a repository, configuration or shared-directory read error.
pub fn preflight(path: &Path) -> Result<FetchPreflight, TrunkError> {
    let repo = git2::Repository::open(path)?;
    let common = repo
        .commondir()
        .canonicalize()
        .map_err(|_| TrunkError::new("git_error", "Shared Git directory is unavailable"))?
        .to_string_lossy()
        .into_owned();
    let config = repo.config()?.snapshot()?;
    let mut remotes = Vec::new();
    for name in applicable_remotes(&repo)? {
        let remote = repo.find_remote(&name)?;
        let mut fingerprint = vec![remote.url().unwrap_or_default().to_owned()];
        for spec in &remote.fetch_refspecs()? {
            if let Some(spec) = spec? {
                fingerprint.push(spec.to_owned());
            }
        }
        // Capability failures are reconsidered when any applicable transport setting changes.
        config.entries(None)?.for_each(|entry| {
            if let (Ok(name), Ok(value)) = (entry.name(), entry.value())
                && !name.starts_with("branch.")
            {
                fingerprint.push(format!("{name}={value}"));
            }
        })?;
        remotes.push((name, fingerprint));
    }
    Ok(FetchPreflight {
        common,
        fetch_head: repo.path().join("FETCH_HEAD"),
        remotes,
        clean: repo.state() == git2::RepositoryState::Clean,
    })
}

#[derive(Debug)]
pub struct FetchOutcome {
    pub result: Result<(), TrunkError>,
    /// This attempt wrote `FETCH_HEAD` metadata before restoring any batch prefix.
    /// This includes partial ref-update failure and excludes stale existing bytes.
    pub metadata_written: bool,
}

#[must_use]
pub fn execute_with_receipt(request: &FetchRequest) -> FetchOutcome {
    match Repository::open(&request.path)
        .map_err(fetch_error)
        .and_then(|repo| execute_repository(&repo, request, append_fetch_head))
    {
        Ok(outcome) => outcome,
        Err(error) => FetchOutcome {
            result: Err(error),
            metadata_written: false,
        },
    }
}

#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn execute_repository(
    repo: &Repository,
    request: &FetchRequest,
    preserve_metadata: impl FnOnce(&Path, &[u8]) -> Result<(), TrunkError>,
) -> Result<FetchOutcome, TrunkError> {
    let config = validate_configuration(repo, &request.remote)?;
    let configured = repo.find_remote(&request.remote).map_err(fetch_error)?;
    let url = configured.url().map_err(fetch_error)?;
    validate_http_headers(&config, url)?;
    validate_http_proxy(&config, &request.remote, url)?;
    validate_url(repo, url)?;
    let ssh = SshAddress::parse(url)?
        .map(|address| resolve_ssh(&config, &address))
        .transpose()?;
    let transport_url = match &ssh {
        Some(ssh) => Some(ssh.url.clone()),
        None if !url.contains("://") && Path::new(url).is_relative() => {
            let path = repo.workdir().unwrap_or_else(|| repo.path()).join(url);
            Some(
                path.to_str()
                    .ok_or_else(|| unsupported("local remote path is not UTF-8"))?
                    .to_owned(),
            )
        }
        None => None,
    };
    let mut remote = match &transport_url {
        Some(url) => {
            let remote = repo.remote_anonymous(url).map_err(fetch_error)?;
            if remote.url().map_err(fetch_error)? != url {
                return Err(unsupported("a chained URL rewrite requires a manual fetch"));
            }
            remote
        }
        None => repo.find_remote(&request.remote).map_err(fetch_error)?,
    };
    reject_checked_out_destinations(repo, &configured)?;
    let refused_http_auth = Cell::new(false);
    let mut options = FetchOptions::new();
    options
        .download_tags(AutotagOption::All)
        .prune(FetchPrune::On)
        .remote_callbacks(credentials(ssh.as_ref(), &refused_http_auth));
    let mut proxy = ProxyOptions::new();
    proxy.auto();
    options.proxy_options(proxy);
    let download_error = |error| {
        if refused_http_auth.get() {
            unsupported("authenticated HTTP remotes require a manual fetch")
        } else {
            fetch_error(error)
        }
    };
    let (specs, adjusted) = effective_refspecs(&configured)?;
    if transport_url.is_some() || adjusted {
        remote
            .download(&specs, Some(&mut options))
            .map_err(download_error)?;
    } else {
        remote
            .download(&[] as &[&str], Some(&mut options))
            .map_err(download_error)?;
    }
    // Download only writes objects. A checkout or ref change while it was in
    // progress must be considered before update_tips or prune touches any ref.
    reject_checked_out_destinations(repo, &configured)?;
    let mut updates = ref_updates(repo, &remote, &configured, false)?;
    let mut filtered = if updates.refusal.is_some() {
        let url = remote.url().map_err(fetch_error)?;
        let mut selective = repo.remote_anonymous(url).map_err(fetch_error)?;
        if selective.url().map_err(fetch_error)? != url {
            return Err(unsupported("a chained URL rewrite requires a manual fetch"));
        }
        let mut proxy = ProxyOptions::new();
        match RemoteProxy::of(&config, &request.remote) {
            RemoteProxy::Through(url) => {
                proxy.url(url);
            }
            RemoteProxy::Disabled => {}
            RemoteProxy::Unset => {
                proxy.auto();
            }
        }
        options.proxy_options(proxy);
        // The second advertisement may contain new refs or objects. Download
        // the entire original scope before recomputing safe destinations.
        selective
            .download(&specs, Some(&mut options))
            .map_err(download_error)?;
        reject_checked_out_destinations(repo, &configured)?;
        updates = ref_updates(repo, &selective, &configured, true)?;
        options.download_tags(AutotagOption::None);
        // This resets only the anonymous remote's active refspecs. Objects are
        // already local; pinned mark_local skips negotiation and pack download.
        selective
            .download(
                &updates.specs.iter().collect::<Vec<_>>(),
                Some(&mut options),
            )
            .map_err(download_error)?;
        reject_checked_out_destinations(repo, &configured)?;
        Some(selective)
    } else {
        None
    };
    let prefix = fetch_head_prefix(repo.path(), request.append_fetch_head)?;
    // update_tips normally truncates this file. Removing old bytes first makes
    // the metadata receipt unambiguous even if it fails before that truncation.
    match std::fs::remove_file(repo.path().join("FETCH_HEAD")) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return Err(metadata_error()),
    }
    let tags = if filtered.is_some() {
        AutotagOption::None
    } else {
        AutotagOption::All
    };
    let tips = filtered.as_mut().unwrap_or(&mut remote);
    let mut result = tips
        .update_tips(None, RemoteUpdateFlags::UPDATE_FETCHHEAD, tags, None)
        .map_err(fetch_error);
    let metadata_written =
        std::fs::metadata(repo.path().join("FETCH_HEAD")).is_ok_and(|metadata| metadata.len() != 0);
    if filtered.is_some() && metadata_written {
        let normalized = normalize_fetch_head_merge(repo, &config, &configured, &request.remote);
        result = result.and(normalized);
    }
    let prune = if filtered.is_some()
        || configured.refspecs().any(|spec| {
            spec.direction() == Direction::Fetch
                && spec
                    .src()
                    .is_ok_and(|source| git2::Oid::from_str(source).is_ok())
        }) {
        prune_guarded(
            repo,
            filtered.as_ref().unwrap_or(&remote),
            &configured,
            &updates.protected,
        )
    } else {
        remote.prune(None).map_err(fetch_error)
    };
    let head = record_remote_head(
        repo,
        filtered.as_ref().unwrap_or(&remote),
        &configured,
        &request.remote,
    );
    result = result.and(prune).and(head);
    // Native update_tips truncates FETCH_HEAD even on the path where writing is
    // disabled. Keep ordinary writing and preserve earlier remotes on failure.
    let result = preserve_metadata(repo.path(), &prefix)
        .and_then(|()| result.and_then(|()| updates.refusal.map_or(Ok(()), Err)));
    Ok(FetchOutcome {
        result,
        metadata_written,
    })
}

fn unsupported(message: &str) -> TrunkError {
    TrunkError::new("unsupported_transport", message)
}

// libgit2 and helper failures can contain credential-bearing URLs. The wire
// contract keeps the stable classification and a safe explanation instead.
fn fetch_error(error: git2::Error) -> TrunkError {
    let mut error = TrunkError::from(error);
    error.message = match error.code.as_str() {
        "git_auth" => "the remote did not accept the available noninteractive credentials",
        "git_certificate" => "the remote certificate or SSH host key is not trusted",
        "git_timeout" => "the remote connection timed out",
        "git_not_found" => "the remote or requested reference could not be found",
        "git_locked" => "another process has locked repository data",
        _ => "the remote fetch could not be completed",
    }
    .into();
    error
}

#[cfg(test)]
mod tests;
