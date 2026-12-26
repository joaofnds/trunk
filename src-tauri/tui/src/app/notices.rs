use std::process::ExitStatus;
use std::{fmt, mem};

use trunk_git::git_path::GitPath;
use trunk_git::search::Query;

use crate::shown_path::shown_path;
use crate::staging::{Refusal, Staging};

pub const NOT_FOLLOWING: &str = "not following changes";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    ReadFailed(String),
    NotFollowing(String),
    NotAFile(GitPath),
    EditorFailed(EditorFailure),
    NotMoved(Staging, Refusal),
    NotFound(Query),
}

impl fmt::Display for Notice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReadFailed(reason) => {
                write!(formatter, "could not read the repository: {reason}")
            }
            Self::NotFollowing(reason) => write!(formatter, "{NOT_FOLLOWING}: {reason}"),
            Self::NotAFile(path) => write!(
                formatter,
                "{} is not a file in the working tree",
                shown_path(path)
            ),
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditorFailure {
    Start(String),
    Exit(ExitStatus),
}

#[derive(Debug, Default)]
pub(crate) struct Notices {
    held: Vec<Notice>,
    not_following: bool,
}

impl Notices {
    pub(crate) fn note(&mut self, notice: Notice) {
        self.held
            .retain(|noted| mem::discriminant(noted) != mem::discriminant(&notice));

        self.held.push(notice);
    }

    pub(crate) fn stop_following(&mut self, reason: String) {
        self.not_following = true;
        self.note(Notice::NotFollowing(reason));
    }

    pub(crate) const fn not_following(&self) -> bool {
        self.not_following
    }

    pub(crate) fn newest(&self) -> Option<&Notice> {
        self.held.last()
    }

    pub(crate) fn key_pressed(&mut self) {
        self.held.retain(|notice| !notice.ends_with_the_next_key());
    }

    pub(crate) fn read_succeeded(&mut self) {
        self.held
            .retain(|notice| !matches!(notice, Notice::ReadFailed(_)));
    }
}
