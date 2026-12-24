//! What a thread is about.

use crate::anchor::Anchor;
use crate::content_pin::{ContentPin, Selection};

/// The one thing a thread is about.
#[derive(Debug, Clone)]
pub enum Target {
    /// Code as a commit or a snapshot has it.
    Diff { anchor: Anchor, scope: Scope },
    /// A commit as a whole.
    Commit(String),
    /// Code as the working-tree file has it.
    CurrentFile { pin: ContentPin, scope: Scope },
    /// Nothing the store recorded, which its columns allow and no command writes.
    None,
}

/// How much of the file a thread about code speaks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Lines,
    /// The file as a whole. The target's lines only say where the file spanned.
    WholeFile,
}

impl Scope {
    /// The scope the window's `whole_file` flag asks for.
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
    /// The commit or snapshot the thread sits on, which a current-file thread has none of.
    #[must_use]
    pub fn commit(&self) -> Option<&str> {
        match self {
            Self::Diff { anchor, .. } => Some(&anchor.commit_oid),
            Self::Commit(oid) => Some(oid),
            Self::CurrentFile { .. } | Self::None => None,
        }
    }

    /// The commit a note about a whole commit is on.
    #[must_use]
    pub fn noted_commit(&self) -> Option<&str> {
        match self {
            Self::Commit(oid) => Some(oid),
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
