use serde::Serialize;
use trunk_git::blob_reader::WorkingTreeFile;
use trunk_git::conflicted_file::{self, MergeRegion, ReadError, Sides};
use trunk_git::error::{Code, TrunkError};
use trunk_git::file_mode;
use trunk_git::object_id::ObjectId;
use ts_rs::TS;

use super::conflict::{
    MergeAttributes, binary_conflict, conflict_entry, merge_revision, read_working_file,
    sides_with_text, text_side,
};
use super::highlighting::{self, MergePresentation};
use super::label::{current_label, incoming_label, is_whole_side};
use super::line_endings::LineEndings;
use crate::word_spans::WordDiffBudget;

#[derive(Debug, Serialize, Clone, TS)]
pub struct MergeSides {
    #[serde(flatten)]
    pub presentation: MergePresentation,
    pub revision: String,
    pub base_oid: Option<ObjectId>,
    pub current_label: Option<String>,
    pub incoming_label: Option<String>,
    pub regions: Vec<MergeRegion>,
}

#[derive(Clone, Copy, serde::Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
pub enum MergeReadPurpose {
    Editor,
    Resolution,
}

impl MergeSides {
    /// The regions of a conflicted file as git left it in the working tree, beside the
    /// two sides the index holds.
    ///
    /// # Errors
    ///
    /// Returns `no_workdir` for a bare repository, `not_conflicted` when the index holds
    /// no conflict for `file_path`, `delete_conflict` when one side deleted the file,
    /// `link_conflict` when a side is a link or submodule, `missing_file` when the working
    /// tree holds no file there, `binary_conflict` when a side or the file is not text,
    /// `unclosed_conflict` when a conflict in the file never closes, `read_error` when
    /// the file will not read, `io_error` or `invalid_oid` when a file git recorded the
    /// operation in will not, and the git error when a blob, a commit or the attributes
    /// will not read.
    pub fn read(
        repo: &git2::Repository,
        file_path: &str,
        purpose: MergeReadPurpose,
    ) -> Result<Self, TrunkError> {
        if repo.workdir().is_none() {
            return Err(TrunkError::new(Code::NoWorkdir, "Bare repository"));
        }

        let conflict = conflict_entry(repo, file_path)?;
        let (our, their) = sides_with_text(&conflict, file_path)?;
        let our_blob = repo.find_blob(our.id)?;
        let their_blob = repo.find_blob(their.id)?;
        let stored = Sides {
            ours: text_side(&our_blob, file_path)?,
            theirs: text_side(&their_blob, file_path)?,
        };
        let working = read_working_text(repo, file_path)?;
        let line_endings = LineEndings::of(&working);
        let sides = Sides {
            ours: &line_endings.given_to(stored.ours),
            theirs: &line_endings.given_to(stored.theirs),
        };
        let attributes = MergeAttributes::read(repo, file_path)?;

        let regions = if working == sides.ours && !attributes.merges_text {
            conflicted_file::unmerged_regions(sides)?
        } else {
            conflicted_file::regions(sides, &working, attributes.marker_size)
                .map_err(|error| unreadable(file_path, error))?
        };
        let presentation = match purpose {
            MergeReadPurpose::Editor => {
                highlighting::sides(file_path, &regions, WordDiffBudget::for_a_file())
            }
            MergeReadPurpose::Resolution => {
                require_a_conflict_block(&regions)?;
                MergePresentation::default()
            }
        };

        Ok(Self {
            presentation,
            revision: merge_revision(working.as_bytes(), &conflict, attributes)?,
            base_oid: displayable_base(&conflict),
            current_label: is_whole_side(regions.iter().map(MergeRegion::ours), sides.ours)
                .then(|| current_label(repo, our))
                .transpose()?
                .flatten(),
            incoming_label: is_whole_side(regions.iter().map(MergeRegion::theirs), sides.theirs)
                .then(|| incoming_label(repo, their))
                .transpose()?
                .flatten(),
            regions,
        })
    }
}

fn displayable_base(conflict: &git2::IndexConflict) -> Option<ObjectId> {
    conflict
        .ancestor
        .as_ref()
        .filter(|entry| file_mode::is_regular_file(entry.mode))
        .map(|entry| entry.id.into())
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
