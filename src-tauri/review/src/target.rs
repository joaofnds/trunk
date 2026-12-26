use crate::anchor::Anchor;
use crate::content_pin::{ContentPin, Selection};
use trunk_git::commit_id::CommitId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Diff {
        anchor: Anchor,
        scope: Scope,
    },
    Commit(CommitId),
    CurrentFile {
        pin: ContentPin,
        scope: Scope,
    },
    /// The store's columns allow it and no command writes it.
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Lines,
    /// The target's lines only say where the file spanned.
    WholeFile,
}

impl Scope {
    #[must_use]
    pub const fn of_flag(whole_file: bool) -> Self {
        if whole_file {
            Self::WholeFile
        } else {
            Self::Lines
        }
    }
}

impl From<Selection> for Scope {
    fn from(selection: Selection) -> Self {
        match selection {
            Selection::WholeFile => Self::WholeFile,
            Selection::Lines { .. } => Self::Lines,
        }
    }
}

impl Target {
    #[must_use]
    pub const fn commit(&self) -> Option<CommitId> {
        match self {
            Self::Diff { anchor, .. } => Some(anchor.commit_oid),
            Self::Commit(oid) => Some(*oid),
            Self::CurrentFile { .. } | Self::None => None,
        }
    }

    #[must_use]
    pub const fn noted_commit(&self) -> Option<CommitId> {
        match self {
            Self::Commit(oid) => Some(*oid),
            Self::Diff { .. } | Self::CurrentFile { .. } | Self::None => None,
        }
    }

    #[must_use]
    pub const fn anchor(&self) -> Option<&Anchor> {
        match self {
            Self::Diff { anchor, .. } => Some(anchor),
            Self::Commit(_) | Self::CurrentFile { .. } | Self::None => None,
        }
    }

    #[must_use]
    pub const fn content_pin(&self) -> Option<&ContentPin> {
        match self {
            Self::CurrentFile { pin, .. } => Some(pin),
            Self::Diff { .. } | Self::Commit(_) | Self::None => None,
        }
    }

    #[must_use]
    pub const fn is_whole_file(&self) -> bool {
        matches!(
            self,
            Self::Diff {
                scope: Scope::WholeFile,
                ..
            } | Self::CurrentFile {
                scope: Scope::WholeFile,
                ..
            }
        )
    }
}
