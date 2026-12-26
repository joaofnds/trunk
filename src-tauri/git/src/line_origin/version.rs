use git2::Oid;
use ts_rs::TS;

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

    #[must_use]
    pub fn line_count(&self) -> u32 {
        line_count(self.text())
    }

    #[must_use]
    pub(crate) fn text(&self) -> &[u8] {
        match self {
            Self::Start(version) => &version.text,
            Self::Uncommitted(version) => &version.text,
        }
    }

    pub(crate) fn any(&self, test: &impl Fn(&[u8]) -> bool) -> bool {
        test(self.text())
            || match self {
                Self::Start(_) => false,
                Self::Uncommitted(version) => version.below.iter().any(|below| below.any(test)),
            }
    }
}

/// Lines as libgit2 counts them: a last line without a newline still counts.
pub(crate) fn line_count(text: &[u8]) -> u32 {
    let terminated = text.strip_suffix(b"\n").unwrap_or(text);
    let lines = if text.is_empty() {
        0
    } else {
        terminated.split(|byte| *byte == b'\n').count()
    };
    u32::try_from(lines).unwrap_or(u32::MAX)
}
