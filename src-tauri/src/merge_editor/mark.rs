use std::collections::HashMap;

use git2::FileMode;
use trunk_git::blob_reader::{self, ResolutionFile};
use trunk_git::conflicted_file;
use trunk_git::error::{Code, TrunkError};
use trunk_git::{file_mode, staging};
use ts_rs::TS;

use super::conflict::{MergeAttributes, conflict_entry, merge_revision};
use super::conversions::CleanConversions;
use super::index::{IndexWorkspace, index_lock, stage_entry};
use super::mode::mode_to_stage;
use crate::user_git;

#[derive(Debug, serde::Serialize, serde::Deserialize, TS)]
pub struct ConfirmedFile {
    pub path: String,
    pub revision: String,
}

#[derive(Debug, serde::Serialize, TS)]
pub struct MarkConfirmation {
    pub files: Vec<ConfirmedFile>,
    pub marked: Vec<String>,
}

impl MarkConfirmation {
    /// # Errors
    ///
    /// Refuses missing conflicts and unreadable working entries.
    pub fn read(repo: &git2::Repository, file_paths: &[String]) -> Result<Self, TrunkError> {
        let mut confirmation = Self {
            files: Vec::with_capacity(file_paths.len()),
            marked: Vec::new(),
        };
        for path in file_paths {
            let snapshot = Snapshot::read(repo, path)?;
            if snapshot.marked {
                confirmation.marked.push(path.clone());
            }
            confirmation.files.push(ConfirmedFile {
                path: path.clone(),
                revision: snapshot.revision,
            });
        }

        Ok(confirmation)
    }
}

/// # Errors
///
/// Refuses the batch if any confirmed working entry or conflict stage has changed.
pub fn mark_resolved(repo: &git2::Repository, files: &[ConfirmedFile]) -> Result<(), TrunkError> {
    if files.is_empty() {
        return Ok(());
    }

    let index = repo.index()?;
    let index_path = index
        .path()
        .ok_or_else(|| TrunkError::new(Code::StageFailed, "Missing index path"))?
        .to_owned();
    let conversions =
        CleanConversions::read(repo, &index_path, files.iter().map(|f| f.path.as_str()))?;
    let objects = objects_to_stage(repo, &index, files)?;
    let regular_paths: Vec<_> = objects
        .iter()
        .filter(|(_, (_, mode))| file_mode::is_regular_file((*mode).into()))
        .map(|(&path, _)| path)
        .collect();

    trunk_git::write_gate::hold(repo, |repo| {
        let _lock = index_lock(repo, &index_path)?;
        conversions.validate(repo, &index_path, &regular_paths)?;
        for file in files {
            Snapshot::validate(repo, file)?;
        }
        IndexWorkspace::beside(&index_path)?.publish(repo, |index| {
            for ConfirmedFile { path, .. } in files {
                stage_entry(index, path, objects.get(path.as_str()).copied())?;
            }
            Ok(())
        })
    })
}

/// The object and mode each of `files` is staged as, the deleted ones left out.
fn objects_to_stage<'a>(
    repo: &git2::Repository,
    index: &git2::Index,
    files: &'a [ConfirmedFile],
) -> Result<HashMap<&'a str, (git2::Oid, FileMode)>, TrunkError> {
    let mut objects = HashMap::new();
    let mut regular = Vec::new();
    for file in files {
        let Some(Resolution { bytes, mode }) = Snapshot::validate(repo, file)?.resolution else {
            continue;
        };

        let path = file.path.as_str();
        match mode {
            FileMode::Link => {
                objects.insert(path, (repo.blob(&bytes)?, mode));
            }
            FileMode::Commit => {
                objects.insert(path, (git2::Oid::from_bytes(&bytes)?, mode));
            }
            _ => regular.push((path, mode)),
        }
    }

    let paths: Vec<_> = regular.iter().map(|&(path, _)| path).collect();
    let converted = staging::converted(repo, index, &paths, user_git::command)?;
    objects.extend(
        regular
            .into_iter()
            .zip(converted)
            .map(|((path, mode), entry)| (path, (entry.id, mode))),
    );

    Ok(objects)
}

struct Snapshot {
    /// `None` where the file was deleted.
    resolution: Option<Resolution>,
    revision: String,
    marked: bool,
}

impl Snapshot {
    fn read(repo: &git2::Repository, path: &str) -> Result<Self, TrunkError> {
        let conflict = conflict_entry(repo, path)?;
        let working = ResolutionFile::read(repo, path)?;
        let attributes = MergeAttributes::read(repo, path)?;
        let Some(working) = working else {
            return Ok(Self {
                resolution: None,
                revision: merge_revision(&[], &conflict, attributes)?,
                marked: false,
            });
        };

        let content_revision = merge_revision(&working.bytes, &conflict, attributes)?;
        let mode = mode_to_stage(repo, &conflict, working.mode)?;
        let revision = format!(
            "{content_revision}:{}:{}:{}:{}:{}",
            working.device,
            working.inode,
            u32::from(working.mode),
            working.permissions,
            u32::from(mode)
        );
        let resolution = Resolution {
            bytes: working.bytes,
            mode,
        };

        Ok(Self {
            marked: resolution.holds_conflict(attributes.marker_size),
            resolution: Some(resolution),
            revision,
        })
    }

    fn validate(repo: &git2::Repository, file: &ConfirmedFile) -> Result<Self, TrunkError> {
        let snapshot = Self::read(repo, &file.path)?;
        if snapshot.revision != file.revision {
            return Err(TrunkError::new(
                Code::ConflictChanged,
                format!(
                    "{} changed. Review the file before marking it resolved.",
                    file.path
                ),
            ));
        }
        Ok(snapshot)
    }
}

/// What a file is staged as once it is marked resolved.
struct Resolution {
    bytes: Vec<u8>,
    mode: FileMode,
}

impl Resolution {
    fn is_regular_file(&self) -> bool {
        file_mode::is_regular_file(self.mode.into())
    }

    fn holds_conflict(&self, marker_size: usize) -> bool {
        self.is_regular_file()
            && !blob_reader::is_binary(&self.bytes)
            && conflicted_file::holds_conflict(&String::from_utf8_lossy(&self.bytes), marker_size)
    }
}
