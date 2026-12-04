//! What the footer tells the reader in place of the keys.

use std::process::ExitStatus;
use std::{fmt, mem};

use crate::detail::RepoPath;
use crate::search::Pattern;
use crate::staging::{Refusal, Staging};

/// What the footer says in place of the keys, until what caused it is over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// The repository would not read again, so the app shows it as it last read.
    ReadFailed(String),
    /// Changes on disk will not be followed.
    NotFollowing(String),
    /// The path asked to edit is not a file in the working tree, as a deleted file's is
    /// not, so no editor opened.
    NotAFile(RepoPath),
    EditorFailed(EditorFailure),
    /// The changes asked to move stayed where they were.
    NotStaged(Staging, Refusal),
    /// No commit in the graph holds what the search looked for.
    NotFound(Pattern),
}

impl fmt::Display for Notice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReadFailed(reason) => {
                write!(formatter, "could not read the repository: {reason}")
            }
            Self::NotFollowing(reason) => write!(formatter, "not following changes: {reason}"),
            Self::NotAFile(path) => write!(formatter, "{path} is not a file in the working tree"),
            Self::EditorFailed(EditorFailure::Start(reason)) => {
                write!(formatter, "could not start the editor: {reason}")
            }
            Self::EditorFailed(EditorFailure::Exit(status)) => {
                write!(formatter, "the editor ended with {status}")
            }
            Self::NotStaged(staging, refusal) => {
                write!(formatter, "could not {staging}: {refusal}")
            }
            Self::NotFound(pattern) => write!(formatter, "no commit matches \"{pattern}\""),
        }
    }
}

impl Notice {
    /// Whether the notice tells of something the last key did, so the next key ends it,
    /// where the others hold for as long as what caused them does.
    const fn ends_with_the_next_key(&self) -> bool {
        match self {
            Self::NotAFile(_) | Self::EditorFailed(_) | Self::NotStaged(..) | Self::NotFound(_) => {
                true
            }
            Self::ReadFailed(_) | Self::NotFollowing(_) => false,
        }
    }
}

/// How an editor the terminal was handed to failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditorFailure {
    /// It would not start, for the reason given.
    Start(String),
    /// It ended with this status, other than success.
    Exit(ExitStatus),
}

/// The notices in force, oldest first, of which the footer shows the newest.
#[derive(Debug, Default)]
pub struct Notices(Vec<Notice>);

impl Notices {
    /// Notes `notice` over the others, in place of one of its kind.
    pub fn note(&mut self, notice: Notice) {
        self.0
            .retain(|noted| mem::discriminant(noted) != mem::discriminant(&notice));

        self.0.push(notice);
    }

    /// The newest notice in force.
    pub fn newest(&self) -> Option<&Notice> {
        self.0.last()
    }

    /// Ends the notices that told of what the last key did.
    pub fn key_pressed(&mut self) {
        self.0.retain(|notice| !notice.ends_with_the_next_key());
    }

    /// Ends the notice that the repository would not read.
    pub fn read_succeeded(&mut self) {
        self.0
            .retain(|notice| !matches!(notice, Notice::ReadFailed(_)));
    }
}
