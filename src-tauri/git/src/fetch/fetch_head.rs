use std::fmt::Display;
use std::io::Write;
use std::path::Path;

use git2::{Config, Repository};

use super::configured::Configured;
use crate::error::{Code, TrunkError};

pub(super) fn read_fetch_head(gitdir: &Path) -> Result<Vec<u8>, TrunkError> {
    match std::fs::read(gitdir.join("FETCH_HEAD")) {
        Ok(contents) => Ok(contents),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(unpreserved(error)),
    }
}

pub(super) fn append_fetch_head(gitdir: &Path, prefix: &[u8]) -> Result<(), TrunkError> {
    if prefix.is_empty() {
        return Ok(());
    }

    let fetched = read_fetch_head(gitdir)?;
    write_fetch_head(gitdir, &[prefix, &fetched].concat())
}

/// `update_tips` normally truncates this file. Removing old bytes first makes the metadata
/// receipt unambiguous even if it fails before that truncation.
pub(super) fn clear_fetch_head(gitdir: &Path) -> Result<(), TrunkError> {
    match std::fs::remove_file(gitdir.join("FETCH_HEAD")) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(unpreserved(error)),
        _ => Ok(()),
    }
}

pub(super) fn has_fetch_head(gitdir: &Path) -> bool {
    std::fs::metadata(gitdir.join("FETCH_HEAD")).is_ok_and(|metadata| metadata.len() != 0)
}

fn write_fetch_head(gitdir: &Path, contents: &[u8]) -> Result<(), TrunkError> {
    let head = gitdir.join("FETCH_HEAD");
    let lock = gitdir.join("FETCH_HEAD.lock");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&lock)
        .map_err(unpreserved)?;
    let mut file = tempfile::NamedTempFile::from_parts(
        file,
        tempfile::TempPath::try_from_path(lock).map_err(unpreserved)?,
    );
    file.write_all(contents).map_err(unpreserved)?;
    file.persist(head).map_err(unpreserved)?;
    Ok(())
}

pub(super) fn unpreserved(why: impl Display) -> TrunkError {
    TrunkError::new(
        Code::FetchMetadata,
        format!("could not preserve fetch metadata: {why}"),
    )
}

fn unreadable_line() -> TrunkError {
    unpreserved("FETCH_HEAD holds a line Trunk cannot read")
}

pub(super) fn normalize_fetch_head_merge(
    repo: &Repository,
    config: &Config,
    configured: &Configured<'_>,
    remote: &str,
) -> Result<(), TrunkError> {
    // Literal specs used to exclude refused destinations are all marked as
    // merge candidates by libgit2. Preserve its writer and descriptions, and
    // restore only that column to the original configured fetch scope.
    let upstream = repo.find_reference("HEAD").ok().and_then(|head| {
        let name = head.symbolic_target().ok()??.strip_prefix("refs/heads/")?;
        (config.get_str(&format!("branch.{name}.remote")).ok()? == remote)
            .then(|| config.get_str(&format!("branch.{name}.merge")).ok())
            .flatten()
    });
    let original = std::fs::read_to_string(repo.path().join("FETCH_HEAD")).map_err(unpreserved)?;
    let mut adjusted = Vec::new();
    for line in original.lines() {
        let mut fields = line.splitn(3, '\t');
        let oid = fields.next().ok_or_else(unreadable_line)?;
        fields.next().ok_or_else(unreadable_line)?;
        let description = fields.next().ok_or_else(unreadable_line)?;
        let name = fetched_ref_name(description).ok_or_else(unreadable_line)?;
        let merge = configured.fetch_specs().any(|spec| {
            spec.src_matches(&name)
                && (!spec.src_bytes().contains(&b'*') || upstream == Some(name.as_str()))
        });
        writeln!(
            adjusted,
            "{oid}\t{}\t{description}",
            if merge { "" } else { "not-for-merge" }
        )
        .map_err(unpreserved)?;
    }
    write_fetch_head(repo.path(), &adjusted)
}

fn fetched_ref_name(description: &str) -> Option<String> {
    for (opening, folder) in [
        ("branch '", "refs/heads/"),
        ("tag '", "refs/tags/"),
        ("'", ""),
    ] {
        if let Some(rest) = description.strip_prefix(opening) {
            let (name, _) = rest.split_once("' of ")?;
            return Some(format!("{folder}{name}"));
        }
    }

    Some("HEAD".to_owned())
}
