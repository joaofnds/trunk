use serde::Serialize;
use trunk_git::conflict_resolution::{ConflictSides, MergeReadPurpose};
use trunk_git::error::TrunkError;
use trunk_git::git_path::GitPath;
use ts_rs::TS;

use super::highlighting::{self, MergePresentation};
use crate::syntax::FileName;
use crate::word_spans::WordDiffBudget;

#[derive(Debug, Serialize, Clone, TS)]
pub struct MergeSides {
    #[serde(flatten)]
    pub presentation: MergePresentation,
    #[serde(flatten)]
    pub sides: ConflictSides,
}

impl MergeSides {
    /// # Errors
    ///
    /// The errors of [`ConflictSides::read`].
    pub fn read(
        repo: &git2::Repository,
        file_path: &GitPath,
        purpose: MergeReadPurpose,
    ) -> Result<Self, TrunkError> {
        let sides = ConflictSides::read(repo, file_path, purpose)?;
        let presentation = match purpose {
            MergeReadPurpose::Editor => highlighting::sides(
                FileName::of(&file_path.to_string()),
                &sides.regions,
                WordDiffBudget::for_a_file(),
            )?,
            MergeReadPurpose::Resolution => MergePresentation::default(),
        };

        Ok(Self {
            presentation,
            sides,
        })
    }
}

#[cfg(test)]
mod tests;
