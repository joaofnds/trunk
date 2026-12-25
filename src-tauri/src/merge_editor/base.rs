use trunk_git::blob_reader::WorkingTreeFile;
use trunk_git::conflicted_file::{self, ShownConflict};
use trunk_git::error::{Code, TrunkError};
use trunk_git::file_mode;
use trunk_git::object_id::ObjectId;
use ts_rs::TS;

use super::conflict::{conflict_entry, conflict_marker_size, read_working_file};
use super::line_endings::LineEndings;

/// The merge base an editor was shown for a file, which a later merge can replace.
#[derive(Clone, Copy)]
pub struct ShownBase<'a> {
    pub file: &'a str,
    pub blob: ObjectId,
}

#[derive(serde::Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MergeBaseSelection {
    pub ordinal: usize,
    pub ours: Vec<String>,
    pub theirs: Vec<String>,
}

#[derive(Debug, serde::Serialize, TS)]
#[serde(tag = "scope", content = "text", rename_all = "lowercase")]
pub enum MergeBaseView {
    Empty,
    Conflict(String),
    File(String),
}

impl MergeBaseView {
    /// Read the indexed ancestor on demand. The displayed sides identify the marked
    /// block. Git can omit its base markers, in which case the full file is exact.
    ///
    /// # Errors
    ///
    /// Returns the conflict lookup error, or a refusal when the base changed, is
    /// missing, is a link, or cannot be displayed as text.
    pub fn read(
        repo: &git2::Repository,
        shown: ShownBase<'_>,
        selection: &MergeBaseSelection,
    ) -> Result<Self, TrunkError> {
        let base = base_text(repo, shown)?;
        let marked = marked_block(repo, shown.file, selection, &base)?;

        Ok(match marked {
            Some(block) if block.is_empty() => Self::Empty,
            Some(block) => Self::Conflict(block.join("\n")),
            None => Self::File(base),
        })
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
                Code::BinaryConflict,
                "The merge base cannot be displayed as text.",
            )
        })
}

/// The base lines git wrote inside the selected conflict's markers, where it wrote any.
fn marked_block(
    repo: &git2::Repository,
    file: &str,
    selected: &MergeBaseSelection,
    base: &str,
) -> Result<Option<Vec<String>>, TrunkError> {
    let Ok(WorkingTreeFile::Text(bytes)) = read_working_file(repo, file) else {
        return Ok(None);
    };
    let Ok(working) = std::str::from_utf8(&bytes) else {
        return Ok(None);
    };

    let shown = ShownConflict {
        ordinal: selected.ordinal,
        ours: &selected.ours,
        theirs: &selected.theirs,
    };
    let marker_size = conflict_marker_size(repo, file)?;
    let base = LineEndings::of(working).given_to(base);
    let block = conflicted_file::marked_ancestor(working, marker_size, shown, &base);
    Ok(block.map(|lines| lines.into_iter().map(str::to_owned).collect()))
}
