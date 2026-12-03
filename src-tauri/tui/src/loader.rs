//! Reads a repository into an `App`.

use std::fmt;
use std::path::Path;

use git2::Repository;
use trunk_git::error::TrunkError;
use trunk_git::graph;
use trunk_git::graph_input::RefVisibility;

use crate::app::App;
use crate::sidebar;

#[derive(Debug)]
pub enum OpenError {
    Git(git2::Error),
    Graph(TrunkError),
}

impl fmt::Display for OpenError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Git(error) => write!(formatter, "{}", error.message()),
            Self::Graph(error) => write!(formatter, "{}", error.message),
        }
    }
}

impl From<git2::Error> for OpenError {
    fn from(error: git2::Error) -> Self {
        Self::Git(error)
    }
}

impl From<TrunkError> for OpenError {
    fn from(error: TrunkError) -> Self {
        Self::Graph(error)
    }
}

/// The repository holding `path`, with its whole history laid out and every ref shown.
///
/// # Errors
///
/// Returns the git error when no repository holds `path` or its refs will not read, and
/// trunk-git's error when its history will not lay out.
pub fn open(path: &Path) -> Result<App, OpenError> {
    let mut repo = Repository::discover(path)?;
    let refs = sidebar::read(&mut repo)?;
    let snapshot = graph::snapshot(&mut repo, &RefVisibility::default())?;
    let layout = snapshot.layout();

    let root = repo.workdir().unwrap_or_else(|| repo.path());
    let name = root.file_name().map_or_else(
        || root.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );

    Ok(App::new(
        name,
        &refs,
        layout.commits,
        layout.max_columns,
        snapshot.worktree_dirty(),
    ))
}
