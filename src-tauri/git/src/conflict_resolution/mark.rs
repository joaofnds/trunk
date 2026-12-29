use std::collections::HashMap;

use git2::FileMode;
use ts_rs::TS;

use super::conflict::{MergeAttributes, conflict_entry, merge_revision};
use super::index::stage_entry;
use super::mode::mode_to_stage;
use crate::error::{Code, TrunkError};
use crate::git_path::{GitPath, ShownPath};
use crate::git_process::UsersGit;
use crate::index_change::change_index;
use crate::working_tree_file::{self, ResolutionFile};
use crate::{conflicted_file, file_mode, staging};

#[derive(Debug, serde::Serialize, serde::Deserialize, TS)]
pub struct ConfirmedFile {
    pub path: GitPath,
    pub revision: String,
}

#[derive(Debug, serde::Serialize, TS)]
pub struct MarkConfirmation {
    pub files: Vec<ConfirmedFile>,
    pub marked: Vec<ShownPath>,
}

impl MarkConfirmation {
    /// # Errors
    ///
    /// Refuses missing conflicts and unreadable working entries.
    pub fn read(repo: &git2::Repository, file_paths: &[GitPath]) -> Result<Self, TrunkError> {
        let mut confirmation = Self {
            files: Vec::with_capacity(file_paths.len()),
            marked: Vec::new(),
        };
        for path in file_paths {
            let snapshot = Snapshot::read(repo, path)?;
            if snapshot.marked {
                confirmation.marked.push(path.into());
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
pub fn mark_resolved(
    repo: &git2::Repository,
    files: &[ConfirmedFile],
    users_git: UsersGit,
) -> Result<(), TrunkError> {
    if files.is_empty() {
        return Ok(());
    }

    let objects = objects_to_stage(repo, files, users_git)?;

    change_index(repo, |index| {
        for file in files {
            Snapshot::validate(repo, file)?;
        }
        for ConfirmedFile { path, .. } in files {
            stage_entry(index, path, objects.get(path).copied())?;
        }

        Ok(())
    })
}

fn objects_to_stage<'a>(
    repo: &git2::Repository,
    files: &'a [ConfirmedFile],
    users_git: UsersGit,
) -> Result<HashMap<&'a GitPath, (git2::Oid, FileMode)>, TrunkError> {
    let mut objects = HashMap::new();
    let mut regular = Vec::new();
    for file in files {
        let Some(Resolution { bytes, mode }) = Snapshot::validate(repo, file)?.resolution else {
            continue;
        };

        let path = &file.path;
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

    let paths = regular
        .iter()
        .map(|&(path, _)| path.as_path())
        .collect::<Result<Vec<_>, _>>()?;
    let converted = staging::converted(repo, &repo.index()?, &paths, users_git)?;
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

    fn read(repo: &git2::Repository, path: &GitPath) -> Result<Self, TrunkError> {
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
}

struct Resolution {
    bytes: Vec<u8>,
    mode: FileMode,
}

impl Resolution {
    fn holds_conflict(&self, marker_size: usize) -> bool {
        self.is_regular_file()
            && !working_tree_file::is_binary(&self.bytes)
            && conflicted_file::holds_conflict(&String::from_utf8_lossy(&self.bytes), marker_size)
    }

    fn is_regular_file(&self) -> bool {
        file_mode::is_regular_file(self.mode.into())
    }
}
