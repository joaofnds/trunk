use tauri::State;
use trunk_git::blob_reader::WorkingTreeFile;
use trunk_git::conflicted_file::{self, MergeRegion, ReadError, Sides};
use trunk_git::error::{Code, TrunkError};
use ts_rs::TS;

use super::on_repository;
use crate::commands::merge_editor::MergePresentation;
use crate::state::{OpenRepos, RepoState};

use super::conflict::{
    binary_conflict, conflict_entry, conflict_marker_size, git_merges_text, merge_revision,
    read_working_file, sides_with_text, text_side,
};
use super::highlighting;
use super::label::{current_label, incoming_label, is_whole_side};
use serde::Serialize;

#[derive(Debug, Serialize, Clone, TS)]
pub struct MergeSides {
    #[serde(flatten)]
    pub presentation: MergePresentation,
    pub revision: String,
    pub base_oid: Option<String>,
    pub current_label: Option<String>,
    pub incoming_label: Option<String>,
    pub regions: Vec<trunk_git::conflicted_file::MergeRegion>,
}

/// # Errors
///
/// Returns the inner error, and `spawn_error` when the blocking task
/// cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn get_merge_sides(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    purpose: Option<MergeReadPurpose>,
    state: State<'_, RepoState>,
) -> Result<MergeSides, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        get_merge_sides_inner(&path, &file_path, purpose.unwrap_or_default(), repos)
    })
    .await
}

#[derive(Default, Clone, Copy, serde::Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
pub enum MergeReadPurpose {
    #[default]
    Editor,
    Resolution,
}

/// The regions of a conflicted file as git left it in the working tree, beside the
/// two sides the index holds.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `no_workdir` for a
/// bare repository, `not_conflicted` when the index holds no conflict for
/// `file_path`, `delete_conflict` when one side deleted the file, `link_conflict`
/// when a side is a link or submodule, `missing_file` when the working tree holds no
/// file there, `binary_conflict` when a side or the file is not text,
/// `unclosed_conflict` when a conflict in the file never closes, `read_error` when
/// the file will not read, and the git error when a blob or the attributes will not
/// read.
pub fn get_merge_sides_inner(
    path: &str,
    file_path: &str,
    purpose: MergeReadPurpose,
    state_map: &OpenRepos,
) -> Result<MergeSides, TrunkError> {
    let repo = state_map.open(path)?;
    if repo.workdir().is_none() {
        return Err(TrunkError::new(Code::NoWorkdir, "Bare repository"));
    }
    let conflict = conflict_entry(&repo, file_path)?;
    let (our, their) = sides_with_text(&conflict, file_path)?;
    let our_blob = repo.find_blob(our.id)?;
    let their_blob = repo.find_blob(their.id)?;
    let sides = Sides {
        ours: text_side(&our_blob, file_path)?,
        theirs: text_side(&their_blob, file_path)?,
    };
    let working = read_working_text(&repo, file_path)?;
    let marker_size = conflict_marker_size(&repo, file_path)?;
    let merges_text = git_merges_text(&repo, file_path)?;

    let regions = if working == sides.ours && !merges_text {
        conflicted_file::unmerged_regions(sides)?
    } else {
        conflicted_file::regions(sides, &working, marker_size)
            .map_err(|error| unreadable(file_path, error))?
    };
    let presentation = match purpose {
        MergeReadPurpose::Editor => highlighting::sides(file_path, &regions),
        MergeReadPurpose::Resolution => {
            require_a_conflict_block(&regions)?;
            MergePresentation::default()
        }
    };

    Ok(MergeSides {
        presentation,
        revision: merge_revision(working.as_bytes(), &conflict, marker_size, merges_text)?,
        base_oid: conflict
            .ancestor
            .as_ref()
            .filter(|entry| entry.mode & 0o170_000 == 0o100_000)
            .map(|entry| entry.id.to_string()),
        current_label: is_whole_side(regions.iter().map(MergeRegion::ours), sides.ours)
            .then(|| current_label(&repo, our))
            .flatten(),
        incoming_label: is_whole_side(regions.iter().map(MergeRegion::theirs), sides.theirs)
            .then(|| incoming_label(&repo, their))
            .flatten(),
        regions,
    })
}

fn read_working_text(repo: &git2::Repository, file_path: &str) -> Result<String, TrunkError> {
    match read_working_file(repo, file_path)? {
        WorkingTreeFile::Text(bytes) => {
            String::from_utf8(bytes).map_err(|_| binary_conflict(file_path))
        }
        WorkingTreeFile::Binary { .. } => Err(binary_conflict(file_path)),
    }
}

fn unreadable(file_path: &str, error: ReadError) -> TrunkError {
    match error {
        ReadError::UnclosedConflict => TrunkError::new(
            Code::UnclosedConflict,
            format!(
                "{file_path} has a conflict whose markers do not close. Fix the markers in your editor, then open it here again."
            ),
        ),
        ReadError::Git(error) => error.into(),
    }
}

fn require_a_conflict_block(regions: &[MergeRegion]) -> Result<(), TrunkError> {
    let holds_one = regions
        .iter()
        .any(|region| matches!(region, MergeRegion::Conflict { .. }));
    if holds_one {
        Ok(())
    } else {
        Err(TrunkError::new(
            Code::NoConflictRegions,
            "No conflict blocks remain. Use Mark Resolved to stage the working file.",
        ))
    }
}
