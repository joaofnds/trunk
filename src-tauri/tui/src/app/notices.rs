//! What the footer tells the reader in place of the keys.

use std::process::ExitStatus;
use std::{fmt, mem};

use trunk_git::search::Query;

use crate::detail::RepoPath;
use crate::staging::{Refusal, Staging};

/// What the footer says beside the commit count for as long as changes on disk are not
/// followed.
pub const NOT_FOLLOWING: &str = "not following changes";

/// What the footer says in place of the keys, until what caused it is over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// The repository would not read again, so the app shows it as it last read.
    ReadFailed(String),
    /// The watch could not start, for the reason given.
    NotFollowing(String),
    /// The path asked to edit is not a file in the working tree, as a deleted file's is
    /// not, so no editor opened.
    NotAFile(RepoPath),
    EditorFailed(EditorFailure),
    /// The changes asked to move stayed where they were.
    NotMoved(Staging, Refusal),
    /// No commit in the graph holds what the search looked for.
    NotFound(Query),
}

impl fmt::Display for Notice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReadFailed(reason) => {
                write!(formatter, "could not read the repository: {reason}")
            }
            Self::NotFollowing(reason) => write!(formatter, "{NOT_FOLLOWING}: {reason}"),
            Self::NotAFile(path) => write!(formatter, "{path} is not a file in the working tree"),
            Self::EditorFailed(EditorFailure::Start(reason)) => {
                write!(formatter, "could not start the editor: {reason}")
            }
            Self::EditorFailed(EditorFailure::Exit(status)) => {
                write!(formatter, "the editor ended with {status}")
            }
            Self::NotMoved(staging, refusal) => {
                write!(formatter, "could not {staging}: {refusal}")
            }
            Self::NotFound(query) => write!(formatter, "no commit matches \"{query}\""),
        }
    }
}

impl Notice {
    /// Whether the notice tells of something the last key did, so the next key ends it,
    /// where the others hold for as long as what caused them does.
    const fn ends_with_the_next_key(&self) -> bool {
        match self {
            Self::NotFollowing(_)
            | Self::NotAFile(_)
            | Self::EditorFailed(_)
            | Self::NotMoved(..)
            | Self::NotFound(_) => true,
            Self::ReadFailed(_) => false,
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

/// The notices in force, of which the footer shows the newest, and whether changes on disk
/// have stopped being followed, which it says for the rest of the session.
#[derive(Debug, Default)]
pub(crate) struct Notices {
    /// Oldest first.
    held: Vec<Notice>,
    not_following: bool,
}

impl Notices {
    /// Notes `notice` over the others, in place of one of its kind.
    pub(crate) fn note(&mut self, notice: Notice) {
        self.held
            .retain(|noted| mem::discriminant(noted) != mem::discriminant(&notice));

        self.held.push(notice);
    }

    /// Notes that changes on disk are no longer followed, for `reason`.
    pub(crate) fn stop_following(&mut self, reason: String) {
        self.not_following = true;
        self.note(Notice::NotFollowing(reason));
    }

    pub(crate) const fn not_following(&self) -> bool {
        self.not_following
    }

    /// The newest notice in force.
    pub(crate) fn newest(&self) -> Option<&Notice> {
        self.held.last()
    }

    /// Ends the notices that told of what the last key did.
    pub(crate) fn key_pressed(&mut self) {
        self.held.retain(|notice| !notice.ends_with_the_next_key());
    }

    /// Ends the notice that the repository would not read.
    pub(crate) fn read_succeeded(&mut self) {
        self.held
            .retain(|notice| !matches!(notice, Notice::ReadFailed(_)));
    }
}
