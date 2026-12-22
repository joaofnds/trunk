use std::io::Write;
use std::path::Path;

use git2::{Config, Direction, Repository};

use crate::error::TrunkError;

pub(super) fn fetch_head_prefix(gitdir: &Path, append: bool) -> Result<Vec<u8>, TrunkError> {
    if !append {
        return Ok(Vec::new());
    }
    match std::fs::read(gitdir.join("FETCH_HEAD")) {
        Ok(contents) => Ok(contents),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(_) => Err(metadata_error()),
    }
}

pub(super) fn append_fetch_head(gitdir: &Path, prefix: &[u8]) -> Result<(), TrunkError> {
    if prefix.is_empty() {
        return Ok(());
    }
    let fetched = fetch_head_prefix(gitdir, true)?;
    write_fetch_head(gitdir, &[prefix, &fetched].concat())
}

fn write_fetch_head(gitdir: &Path, contents: &[u8]) -> Result<(), TrunkError> {
    let head = gitdir.join("FETCH_HEAD");
    let lock = gitdir.join("FETCH_HEAD.lock");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&lock)
        .map_err(|_| metadata_error())?;
    let mut file = tempfile::NamedTempFile::from_parts(
        file,
        tempfile::TempPath::try_from_path(lock).map_err(|_| metadata_error())?,
    );
    file.write_all(contents).map_err(|_| metadata_error())?;
    file.persist(head).map_err(|_| metadata_error())?;
    Ok(())
}

pub(super) fn metadata_error() -> TrunkError {
    TrunkError::new("fetch_metadata", "could not preserve fetch metadata")
}

#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
pub(super) fn normalize_fetch_head_merge(
    repo: &Repository,
    config: &Config,
    configured: &git2::Remote<'_>,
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
    let original =
        std::fs::read_to_string(repo.path().join("FETCH_HEAD")).map_err(|_| metadata_error())?;
    let mut adjusted = Vec::new();
    for line in original.lines() {
        let mut fields = line.splitn(3, '\t');
        let oid = fields.next().ok_or_else(metadata_error)?;
        fields.next().ok_or_else(metadata_error)?;
        let description = fields.next().ok_or_else(metadata_error)?;
        let name = if let Some(description) = description.strip_prefix("branch '") {
            format!(
                "refs/heads/{}",
                description
                    .split_once("' of ")
                    .ok_or_else(metadata_error)?
                    .0
            )
        } else if let Some(description) = description.strip_prefix("tag '") {
            format!(
                "refs/tags/{}",
                description
                    .split_once("' of ")
                    .ok_or_else(metadata_error)?
                    .0
            )
        } else if let Some(description) = description.strip_prefix('\'') {
            description
                .split_once("' of ")
                .ok_or_else(metadata_error)?
                .0
                .to_owned()
        } else {
            "HEAD".into()
        };
        let merge = configured.refspecs().any(|spec| {
            spec.direction() == Direction::Fetch
                && spec.src_matches(&name)
                && (!spec.src_bytes().contains(&b'*') || upstream == Some(name.as_str()))
        });
        writeln!(
            adjusted,
            "{oid}\t{}\t{description}",
            if merge { "" } else { "not-for-merge" }
        )
        .map_err(|_| metadata_error())?;
    }
    write_fetch_head(repo.path(), &adjusted)
}
