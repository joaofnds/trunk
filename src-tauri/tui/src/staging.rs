use std::fmt;
use std::slice;

use git2::Repository;
use trunk_git::diff::Hunk;
use trunk_git::error::{Code, TrunkError};
use trunk_git::git_path::GitPath;
use trunk_git::git_process;
use trunk_git::shown_hunk::ShownHunk;
use trunk_git::staging::{LineSelection, stage_lines, stage_paths, unstage_lines, unstage_paths};

use crate::diff::view_options;
use crate::shown_path::shown_path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Staging {
    Stage(Part),
    Unstage(Part),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    File(GitPath),
    Hunk(GitPath, Hunk),
}

impl Staging {
    /// # Errors
    ///
    /// Returns why the changes stayed where they were.
    pub fn run(&self, repo: &Repository) -> Result<(), Refusal> {
        match self {
            Self::Stage(Part::File(path)) => Ok(stage_paths(
                repo,
                slice::from_ref(path),
                git_process::on_path,
            )?),
            Self::Stage(Part::Hunk(path, shown)) => stage_hunk(repo, path, shown),
            Self::Unstage(Part::File(path)) => Ok(unstage_paths(repo, slice::from_ref(path))?),
            Self::Unstage(Part::Hunk(path, shown)) => unstage_hunk(repo, path, shown),
        }
    }
}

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
            Self::File(path) => formatter.write_str(&shown_path(path)),
            Self::Hunk(path, _) => write!(formatter, "a hunk of {}", shown_path(path)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    Conflicted,
    /// The index holds another path where this one goes, a file where this is a directory
    /// or the reverse, and moving this one first would drop that one from the index.
    Collides,
    Stale,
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

fn stage_hunk(repo: &Repository, path: &GitPath, shown: &Hunk) -> Result<(), Refusal> {
    let shown = ShownHunk::of(shown);
    stage_lines(
        repo,
        path,
        |hunk| shown.matches(hunk),
        LineSelection::WholeHunk,
        &view_options(),
    )?;

    Ok(())
}

fn unstage_hunk(repo: &Repository, path: &GitPath, shown: &Hunk) -> Result<(), Refusal> {
    let shown = ShownHunk::of(shown);
    unstage_lines(
        repo,
        path,
        |hunk| shown.matches(hunk),
        LineSelection::WholeHunk,
        &view_options(),
    )?;

    Ok(())
}

#[cfg(test)]
mod tests;
