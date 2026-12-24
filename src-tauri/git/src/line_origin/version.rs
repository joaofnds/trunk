use git2::Oid;
use ts_rs::TS;

use super::line_count;
use crate::error::TrunkError;
use crate::history_start::HistoryStart;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "UncommittedChangeKind")]
pub enum UncommittedChange {
    Staged,
    Unstaged,
    Untracked,
    Stashed,
    KeptByReview,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartVersion {
    pub(crate) start: HistoryStart,
    pub(crate) text: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UncommittedVersion {
    pub(crate) text: Vec<u8>,
    pub(crate) change: UncommittedChange,
    pub(crate) below: Vec<Version>,
}

/// A version of a file: a history start, or a version an uncommitted change made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Version {
    Start(StartVersion),
    Uncommitted(UncommittedVersion),
}

impl Version {
    /// The version's id, the blob id of its text. For the working tree it equals the
    /// id libgit2's diff reports, and writes nothing.
    ///
    /// # Errors
    ///
    /// Returns libgit2's error when it cannot hash the text.
    pub fn id(&self) -> Result<Oid, TrunkError> {
        Ok(Oid::hash_object(git2::ObjectType::Blob, self.text())?)
    }

    /// How many lines the version has, as libgit2 counts them.
    #[must_use]
    pub fn line_count(&self) -> u32 {
        line_count(self.text())
    }

    /// The version's text, in the form Git stores it.
    #[must_use]
    pub(crate) fn text(&self) -> &[u8] {
        match self {
            Self::Start(version) => &version.text,
            Self::Uncommitted(version) => &version.text,
        }
    }

    /// Whether `test` holds for the text of this version or of any below it.
    pub(crate) fn any(&self, test: &impl Fn(&[u8]) -> bool) -> bool {
        test(self.text())
            || match self {
                Self::Start(_) => false,
                Self::Uncommitted(version) => version.below.iter().any(|below| below.any(test)),
            }
    }
}
