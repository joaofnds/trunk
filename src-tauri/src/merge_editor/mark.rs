use std::path::Path;

use git2::FileMode;
use trunk_git::blob_reader::{self, ResolutionFile};
use trunk_git::conflicted_file;
use trunk_git::error::{Code, TrunkError};
use trunk_git::file_mode;
use ts_rs::TS;

use super::clean::{CleanConversions, clean_blob};
use super::conflict::{MergeAttributes, conflict_entry, merge_revision};
use super::index::{IndexWorkspace, index_lock, stage_entry};
use super::mode::mode_to_stage;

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

    let index_path = repo
        .index()?
        .path()
        .ok_or_else(|| TrunkError::new(Code::StageFailed, "Missing index path"))?
        .to_owned();
    let conversions =
        CleanConversions::read(repo, &index_path, files.iter().map(|f| f.path.as_str()))?;
    let mut regular_paths = Vec::new();
    let mut objects = Vec::with_capacity(files.len());
    for file in files {
        let Some(resolution) = Snapshot::validate(repo, file)?.resolution else {
            objects.push(None);
            continue;
        };

        if resolution.is_regular_file() {
            regular_paths.push(file.path.as_str());
        }
        objects.push(Some(resolution.object(repo, &index_path, &file.path)?));
    }
    trunk_git::write_gate::hold(repo, |repo| {
        let _lock = index_lock(repo, &index_path)?;
        conversions.validate(repo, &index_path, &regular_paths)?;
        for file in files {
            Snapshot::validate(repo, file)?;
        }
        IndexWorkspace::beside(&index_path)?.publish(repo, |index| {
            for (file, object) in files.iter().zip(objects) {
                stage_entry(index, &file.path, object)?;
            }
            Ok(())
        })
    })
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

    fn object(
        &self,
        repo: &git2::Repository,
        index: &Path,
        path: &str,
    ) -> Result<(git2::Oid, FileMode), TrunkError> {
        let oid = match self.mode {
            FileMode::Link => repo.blob(&self.bytes)?,
            FileMode::Commit => git2::Oid::from_bytes(&self.bytes)?,
            _ => clean_blob(repo, index, path, &self.bytes)?,
        };

        Ok((oid, self.mode))
    }
}
