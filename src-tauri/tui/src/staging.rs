//! Moves a file's changes between the working tree and the index through
//! `trunk_git::staging`: a whole file, or the hunk of its diff the reader was shown.

use std::fmt;

use git2::Repository;
use trunk_git::diff::Hunk;
use trunk_git::error::{Code, TrunkError};
use trunk_git::staging::{LineSelection, stage_lines, stage_paths, unstage_lines, unstage_paths};
use trunk_git::users_git;

use crate::detail::RepoPath;
use crate::diff::view_options;

/// A file's changes the reader asked to move between the working tree and the index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Staging {
    Stage(Part),
    Unstage(Part),
}

/// Which of a file's changes staging moves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    /// Every change to the file at the path.
    File(RepoPath),
    /// The hunk of the file's diff the reader was shown.
    Hunk(RepoPath, Hunk),
}

impl Staging {
    /// Moves the changes in `repo`.
    ///
    /// # Errors
    ///
    /// Returns why the changes stayed where they were.
    pub fn run(&self, repo: &Repository) -> Result<(), Refusal> {
        match self {
            Self::Stage(Part::File(path)) => {
                Ok(stage_paths(repo, &[path.as_bytes()], users_git::on_path)?)
            }
            Self::Stage(Part::Hunk(path, shown)) => stage_hunk(repo, path, shown),
            Self::Unstage(Part::File(path)) => Ok(unstage_paths(repo, &[path.as_bytes()])?),
            Self::Unstage(Part::Hunk(path, shown)) => unstage_hunk(repo, path, shown),
        }
    }
}

/// What was asked, as "stage a.txt" or "unstage a hunk of a.txt".
impl fmt::Display for Staging {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stage(part) => write!(formatter, "stage {part}"),
            Self::Unstage(part) => write!(formatter, "unstage {part}"),
        }
    }
}

impl fmt::Display for Part {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File(path) => write!(formatter, "{path}"),
            Self::Hunk(path, _) => write!(formatter, "a hunk of {path}"),
        }
    }
}

/// Why a file's changes stayed where they were. The index is left as it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The file has a conflict now, which resolving it settles and staging does not.
    Conflicted,
    /// The index holds another path where this one goes, a file where this is a directory
    /// or the reverse, and moving this one first would drop that one from the index.
    Collides,
    /// The file no longer has the hunk its diff showed.
    Stale,
    /// Git's or the system's own reason, such as another git holding `index.lock`.
    Git(String),
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Conflicted => formatter.write_str("it has a conflict now"),
            Self::Collides => formatter
                .write_str("it collides with another path in the index, which has to move first"),
            Self::Stale => formatter.write_str("the file changed since its diff was shown"),
            Self::Git(reason) => formatter.write_str(reason),
        }
    }
}

impl From<TrunkError> for Refusal {
    fn from(error: TrunkError) -> Self {
        match error.code {
            Code::FileConflicted => Self::Conflicted,
            Code::IndexConflict => Self::Collides,
            Code::StaleHunk => Self::Stale,
            _ => Self::Git(error.message),
        }
    }
}

/// Stages the hunk `shown` of the unstaged diff of the file at `path`, and nothing else
/// of the file.
fn stage_hunk(repo: &Repository, path: &RepoPath, shown: &Hunk) -> Result<(), Refusal> {
    stage_lines(
        repo,
        path.as_bytes(),
        |hunk| hunk.is_shown_as(shown),
        LineSelection::WholeHunk,
        &view_options(),
    )?;

    Ok(())
}

/// Unstages the hunk `shown` of the staged diff of the file at `path`, and nothing else
/// of the file.
fn unstage_hunk(repo: &Repository, path: &RepoPath, shown: &Hunk) -> Result<(), Refusal> {
    unstage_lines(
        repo,
        path.as_bytes(),
        |hunk| hunk.is_shown_as(shown),
        LineSelection::WholeHunk,
        &view_options(),
    )?;

    Ok(())
}

#[cfg(test)]
mod tests;
