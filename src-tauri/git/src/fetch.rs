//! Noninteractive native fetching and Git ref/metadata safety checks.
//! The caller runs this blocking transport in an isolated process with a deadline.

mod configuration;
mod credentials;
mod destinations;
mod fetch_head;
mod http;
mod ref_updates;
mod ssh;
mod transport;

use std::cell::Cell;
use std::path::{Path, PathBuf};

use crate::error::{Code, TrunkError};
use configuration::validate_configuration;
use destinations::reject_checked_out_destinations;
use fetch_head::{
    append_fetch_head, clear_fetch_head, has_fetch_head, normalize_fetch_head_merge,
    read_fetch_head,
};
use git2::{AutotagOption, Config, Remote, RemoteUpdateFlags, Repository};
use http::RemoteProxy;
use ref_updates::{
    RefUpdates, effective_refspecs, fetches_an_object_id, prune_guarded, record_remote_head,
    ref_updates,
};
use serde::{Deserialize, Serialize};
use transport::{Downloads, Transport, unrewritten_remote};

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
        .map_err(|_| TrunkError::new(Code::GitError, "Shared Git directory is unavailable"))?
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

fn execute_repository(
    repo: &Repository,
    request: &FetchRequest,
    preserve_metadata: impl FnOnce(&Path, &[u8]) -> Result<(), TrunkError>,
) -> Result<FetchOutcome, TrunkError> {
    let config = validate_configuration(repo, &request.remote)?;
    let attempt = Attempt {
        repo,
        name: &request.remote,
        configured: repo.find_remote(&request.remote).map_err(fetch_error)?,
        config,
    };
    let mut downloaded = attempt.download()?;

    let earlier = if request.append_fetch_head {
        read_fetch_head(repo.path())?
    } else {
        Vec::new()
    };
    clear_fetch_head(repo.path())?;
    let (updated, metadata_written) = attempt.update_refs(&mut downloaded);
    // Native update_tips truncates FETCH_HEAD even on the path where writing is
    // disabled. Keep ordinary writing and preserve earlier remotes on failure.
    let preserved = preserve_metadata(repo.path(), &earlier);

    let refused = downloaded.updates.refusal.map_or(Ok(()), Err);
    Ok(FetchOutcome {
        result: preserved.and(updated).and(refused),
        metadata_written,
    })
}

struct Attempt<'repo> {
    repo: &'repo Repository,
    name: &'repo str,
    config: Config,
    configured: Remote<'repo>,
}

struct Downloaded<'repo> {
    remote: Remote<'repo>,
    updates: RefUpdates,
    /// `remote` fetches everything but the destinations that `updates` refuses.
    narrowed: bool,
}

impl<'repo> Attempt<'repo> {
    fn download(&self) -> Result<Downloaded<'repo>, TrunkError> {
        let mut transport = Transport::open(self.repo, &self.config, &self.configured, self.name)?;
        self.reject_checked_out_destinations()?;

        let refused_http_auth = Cell::new(false);
        let mut downloads = Downloads::new(transport.ssh.as_ref(), &refused_http_auth);
        let (specs, adjusted) = effective_refspecs(&self.configured)?;
        let named = if transport.readdressed || adjusted {
            specs.as_slice()
        } else {
            &[]
        };
        downloads.fetch(&mut transport.remote, named)?;
        // Download only writes objects. A checkout or ref change while it was in
        // progress must be considered before update_tips or prune touches any ref.
        self.reject_checked_out_destinations()?;
        let updates = ref_updates(self.repo, &transport.remote, &self.configured)?;
        if updates.refusal.is_some() {
            return self.download_without_refused(&transport.remote, &mut downloads, &specs);
        }

        Ok(Downloaded {
            remote: transport.remote,
            updates,
            narrowed: false,
        })
    }

    fn download_without_refused(
        &self,
        refused: &Remote<'_>,
        downloads: &mut Downloads<'_>,
        specs: &[String],
    ) -> Result<Downloaded<'repo>, TrunkError> {
        let mut remote = unrewritten_remote(self.repo, refused.url().map_err(fetch_error)?)?;
        downloads.route_through(&RemoteProxy::of(&self.config, self.name));
        // The second advertisement may contain new refs or objects. Download
        // the entire original scope before recomputing safe destinations.
        downloads.fetch(&mut remote, specs)?;
        self.reject_checked_out_destinations()?;
        let updates = ref_updates(self.repo, &remote, &self.configured)?;
        downloads.narrow_to(&mut remote, &updates.specs)?;
        self.reject_checked_out_destinations()?;

        Ok(Downloaded {
            remote,
            updates,
            narrowed: true,
        })
    }

    fn reject_checked_out_destinations(&self) -> Result<(), TrunkError> {
        reject_checked_out_destinations(self.repo, &self.configured)
    }

    /// Runs every step whatever the ones before it answered, and reports the first failure
    /// with whether `FETCH_HEAD` was written.
    fn update_refs(&self, downloaded: &mut Downloaded<'_>) -> (Result<(), TrunkError>, bool) {
        let Downloaded {
            remote,
            updates,
            narrowed,
        } = downloaded;
        let tags = if *narrowed {
            AutotagOption::None
        } else {
            AutotagOption::All
        };
        let updated = remote
            .update_tips(None, RemoteUpdateFlags::UPDATE_FETCHHEAD, tags, None)
            .map_err(fetch_error);
        let metadata_written = has_fetch_head(self.repo.path());
        let normalized = if *narrowed && metadata_written {
            normalize_fetch_head_merge(self.repo, &self.config, &self.configured, self.name)
        } else {
            Ok(())
        };
        let pruned = if *narrowed || fetches_an_object_id(&self.configured) {
            prune_guarded(self.repo, remote, &self.configured, &updates.protected)
        } else {
            remote.prune(None).map_err(fetch_error)
        };
        let recorded = record_remote_head(self.repo, remote, &self.configured, self.name);

        let result = updated.and(normalized).and(pruned).and(recorded);
        (result, metadata_written)
    }
}

fn unsupported(message: &str) -> TrunkError {
    TrunkError::new(Code::UnsupportedTransport, message)
}

// libgit2 and helper failures can contain credential-bearing URLs. The wire
// contract keeps the stable classification and a safe explanation instead.
fn fetch_error(error: git2::Error) -> TrunkError {
    let mut error = TrunkError::from(error);
    error.message = match error.code {
        Code::GitAuth => "the remote did not accept the available noninteractive credentials",
        Code::GitCertificate => "the remote certificate or SSH host key is not trusted",
        Code::GitTimeout => "the remote connection timed out",
        Code::GitNotFound => "the remote or requested reference could not be found",
        Code::GitLocked => "another process has locked repository data",
        _ => "the remote fetch could not be completed",
    }
    .into();
    error
}

#[cfg(test)]
mod tests;
