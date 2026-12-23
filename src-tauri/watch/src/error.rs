//! Why a repository could not be watched.

use std::{error, fmt, io};

#[derive(Debug)]
pub enum WatchError {
    Open(git2::Error),
    /// The worktree or its git directories would not resolve to paths to watch.
    Resolve(io::Error),
    Watch(notify::Error),
}

impl From<git2::Error> for WatchError {
    fn from(error: git2::Error) -> Self {
        Self::Open(error)
    }
}

impl From<io::Error> for WatchError {
    fn from(error: io::Error) -> Self {
        Self::Resolve(error)
    }
}

impl From<notify::Error> for WatchError {
    fn from(error: notify::Error) -> Self {
        Self::Watch(error)
    }
}

impl fmt::Display for WatchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open(error) => formatter.write_str(error.message()),
            Self::Resolve(error) => write!(formatter, "{error}"),
            Self::Watch(error) => write!(formatter, "{error}"),
        }
    }
}

impl error::Error for WatchError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::Open(error) => Some(error),
            Self::Resolve(error) => Some(error),
            Self::Watch(error) => Some(error),
        }
    }
}
