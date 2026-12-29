use ts_rs::TS;

use super::conflict::conflict_entry;
use super::sides::{ConflictSides, MergeReadPurpose};
use crate::conflicted_file::{self, ShownConflict};
use crate::error::{Code, TrunkError};
use crate::file_mode;
use crate::git_path::GitPath;
use crate::object_id::ObjectId;

#[derive(Clone, Copy)]
pub struct ShownBase<'a> {
    pub file: &'a GitPath,
    pub blob: ObjectId,
}

#[derive(serde::Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MergeBaseSelection {
    pub ordinal: usize,
    pub ours: Vec<String>,
    pub theirs: Vec<String>,
}

#[derive(Debug, PartialEq, Eq, serde::Serialize, TS)]
#[serde(tag = "scope", content = "text", rename_all = "lowercase")]
pub enum MergeBaseView {
    Empty,
    Conflict(String),
    File(String),
}

impl MergeBaseView {
    /// # Errors
    ///
    /// Returns the conflict lookup error, a refusal when the base changed, is missing, is
    /// a link, or cannot be displayed as text, or the error that keeps the file from being
    /// read as a conflict.
    pub fn read(
        repo: &git2::Repository,
        shown: ShownBase<'_>,
        selection: &MergeBaseSelection,
    ) -> Result<Self, TrunkError> {
        let base = base_text(repo, shown)?;
        let sides = ConflictSides::read(repo, shown.file, MergeReadPurpose::Editor)?;
        let conflict = ShownConflict {
            ordinal: selection.ordinal,
            ours: &selection.ours,
            theirs: &selection.theirs,
        };

        Ok(
            match conflicted_file::ancestor_of(conflict, &sides.regions, &base)? {
                Some(lines) if lines.is_empty() => Self::Empty,
                Some(lines) => Self::Conflict(lines.join("\n")),
                None => Self::File(base),
            },
        )
    }
}

fn base_text(repo: &git2::Repository, shown: ShownBase<'_>) -> Result<String, TrunkError> {
    let entry = conflict_entry(repo, shown.file)?
        .ancestor
        .filter(|entry| file_mode::is_regular_file(entry.mode) && entry.id == shown.blob.oid())
        .ok_or_else(|| {
            TrunkError::new(
                Code::BaseUnavailable,
                "The merge base for this file is no longer available.",
            )
        })?;
    let blob = repo.find_blob(entry.id)?;

    std::str::from_utf8(blob.content())
        .ok()
        .filter(|_| !blob.is_binary())
        .map(str::to_owned)
        .ok_or_else(|| {
            TrunkError::new(
                Code::BaseUnavailable,
                "The merge base cannot be displayed as text.",
            )
        })
}
