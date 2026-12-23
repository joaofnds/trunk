//! The repository a review verb runs in.

use std::path::PathBuf;
use trunk_git::error::{Code, TrunkError};

/// The canonical repo path the store keys by: `--repo` or the working
/// directory, resolved to the repo's workdir root through the same
/// `std::fs::canonicalize` the app uses. A symlinked or subdirectory
/// invocation must land on the app's exact key.
#[expect(
    clippy::disallowed_methods,
    reason = "a command line means the repository of the folder it runs in"
)]
pub(crate) fn discover_repo(repo: Option<PathBuf>) -> Result<PathBuf, TrunkError> {
    let start = match repo {
        Some(path) => path,
        None => std::env::current_dir().map_err(|e| TrunkError::new(Code::Io, e.to_string()))?,
    };

    let discovered = git2::Repository::discover(&start)?;
    let workdir = discovered
        .workdir()
        .ok_or_else(|| TrunkError::new(Code::BareRepo, "bare repositories hold no reviews"))?;

    std::fs::canonicalize(workdir).map_err(|e| TrunkError::new(Code::Io, e.to_string()))
}
