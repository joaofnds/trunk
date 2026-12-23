use tauri::State;
use trunk_git::blob_reader::WorkingTreeFile;
use trunk_git::conflicted_file::{self, ShownConflict};
use trunk_git::error::{Code, TrunkError};
use ts_rs::TS;

use super::conflict::{conflict_entry, conflict_marker_size, read_working_file};
use super::on_repository;
use crate::state::{OpenRepos, RepoState};

/// Read the selected conflict's merge base.
///
/// # Errors
///
/// Returns the read error, or `spawn_error` when the worker cannot join.
#[tauri::command]
pub async fn get_merge_base(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    base_oid: String,
    selection: Option<MergeBaseSelection>,
    state: State<'_, RepoState>,
) -> Result<MergeBaseView, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        get_merge_base_inner(&path, &file_path, &base_oid, selection.as_ref(), repos)
    })
    .await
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

/// Read the indexed ancestor on demand. The displayed sides identify the marked
/// block. Git can omit its base markers, in which case the full file is exact.
///
/// # Errors
///
/// Returns the repository or conflict lookup error, or a refusal when the base
/// changed, is missing, is a link, or cannot be displayed as text.
pub fn get_merge_base_inner(
    path: &str,
    file_path: &str,
    base_oid: &str,
    selection: Option<&MergeBaseSelection>,
    state_map: &OpenRepos,
) -> Result<MergeBaseView, TrunkError> {
    let repo = state_map.open(path)?;
    let conflict = conflict_entry(&repo, file_path)?;
    let entry = conflict
        .ancestor
        .filter(|entry| entry.mode & 0o170_000 == 0o100_000 && entry.id.to_string() == base_oid)
        .ok_or_else(|| {
            TrunkError::new(
                Code::BaseUnavailable,
                "The merge base for this file is no longer available.",
            )
        })?;
    let blob = repo.find_blob(entry.id)?;
    let unsupported = || {
        TrunkError::new(
            Code::BinaryConflict,
            "The merge base cannot be displayed as text.",
        )
    };
    if blob.is_binary() {
        return Err(unsupported());
    }
    let base = std::str::from_utf8(blob.content()).map_err(|_| unsupported())?;
    if let Some(selected) = selection
        && let Ok(WorkingTreeFile::Text(bytes)) = read_working_file(&repo, file_path)
        && let Ok(working) = std::str::from_utf8(&bytes)
        && let Some(excerpt) = conflicted_file::marked_ancestor(
            working,
            conflict_marker_size(&repo, file_path)?,
            ShownConflict {
                ordinal: selected.ordinal,
                ours: &selected.ours,
                theirs: &selected.theirs,
            },
            base,
        )
    {
        return Ok(if excerpt.is_empty() {
            MergeBaseView::Empty
        } else {
            MergeBaseView::Conflict(excerpt.join("\n"))
        });
    }
    Ok(MergeBaseView::File(base.to_owned()))
}
