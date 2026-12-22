use git2::{Config, Repository};

use super::{fetch_error, unsupported};
use crate::error::TrunkError;

#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
pub(super) fn validate_configuration(
    repo: &Repository,
    remote: &str,
) -> Result<Config, TrunkError> {
    if repo.state() != git2::RepositoryState::Clean {
        return Err(TrunkError::new(
            "fetch_mid_operation",
            "the repository has an unfinished Git operation",
        ));
    }
    let config = repo
        .config()
        .and_then(|mut live| live.snapshot())
        .map_err(fetch_error)?;
    let mut entries = config.entries(None).map_err(fetch_error)?;
    let fetch_key = format!("remote.{remote}.fetch");
    let mut has_submodules = repo
        .workdir()
        .is_some_and(|workdir| workdir.join(".gitmodules").exists());
    while let Some(entry) = entries.next() {
        let entry = entry.map_err(fetch_error)?;
        let name = entry.name().map_err(fetch_error)?;
        let value = entry.value().map_err(fetch_error)?;
        has_submodules |= name.starts_with("submodule.");
        if name == fetch_key && value.starts_with('^') {
            return Err(unsupported(
                "negative fetch refspecs are not supported by the background transport",
            ));
        }
        if name == fetch_key {
            let value = value.strip_prefix('+').unwrap_or(value);
            let (source, destination) = value.split_once(':').unwrap_or((value, ""));
            if !destination.is_empty() && !destination.starts_with("refs/") {
                return Err(unsupported(
                    "fetch destinations outside refs/ require a manual fetch",
                ));
            }
            if !source.starts_with("refs/")
                && source != "HEAD"
                && git2::Oid::from_str(source).is_err()
            {
                return Err(unsupported(
                    "abbreviated fetch sources require a manual fetch",
                ));
            }
        }
        if name == "extensions.partialclone"
            || (name == format!("remote.{remote}.promisor") && value == "true")
        {
            return Err(unsupported(
                "partial-clone object filters require a manual fetch",
            ));
        }
        if name == format!("remote.{remote}.uploadpack") && value != "git-upload-pack" {
            return Err(unsupported(
                "a custom upload-pack command requires a manual fetch",
            ));
        }
    }
    drop(entries);
    let recursive = config
        .get_bool(&format!("remote.{remote}.fetchRecurseSubmodules"))
        .ok()
        .or_else(|| config.get_bool("fetch.recurseSubmodules").ok());
    // Enumerating libgit2 submodules opens the index and HEAD tree, even when
    // there are no submodules. Background checks need only know whether the
    // nonrecursive transport would omit configured submodule work.
    if has_submodules && recursive != Some(false) {
        return Err(unsupported(
            "recursive submodule fetching requires a manual fetch; set fetch.recurseSubmodules=false for background checks",
        ));
    }
    Ok(config)
}

pub(super) fn validate_url(repo: &Repository, url: &str) -> Result<(), TrunkError> {
    if let Some((scheme, rest)) = url.split_once("://") {
        if !matches!(scheme, "http" | "https" | "ssh" | "git" | "file") {
            return Err(unsupported(
                "this remote URL requires a transport helper that background fetch does not support",
            ));
        }
        if matches!(scheme, "http" | "https")
            && rest
                .split(['/', '?', '#'])
                .next()
                .is_some_and(|authority| authority.contains('@'))
        {
            return Err(unsupported(
                "HTTP remote URLs with embedded credentials require a manual fetch",
            ));
        }
    } else if url.split_once(':').is_some_and(|(prefix, suffix)| {
        suffix.starts_with(':') && !prefix.contains('@') && !prefix.contains('[')
    }) {
        return Err(unsupported(
            "remote transport helpers require a manual fetch",
        ));
    }
    if repo.is_shallow() {
        return Err(unsupported(
            "automatic fetching of shallow repositories is unavailable; fetch manually",
        ));
    }
    Ok(())
}
