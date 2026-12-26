use std::path::{Path, PathBuf};

use trunk_git::error::TrunkError;

/// The canonical repo path the store keys by: `--repo` or the working
/// directory, resolved to the folder the window opens that repository by, through
/// the same `std::fs::canonicalize` the app uses. A symlinked or subdirectory
/// invocation must land on the app's exact key.
#[expect(
    clippy::disallowed_methods,
    reason = "a command line means the repository of the folder it runs in"
)]
pub(crate) fn discover_repo(repo: Option<PathBuf>) -> Result<PathBuf, TrunkError> {
    let start = match repo {
        Some(path) => path,
        None => std::env::current_dir()?,
    };

    let discovered = git2::Repository::discover(&start)?;

    Ok(std::fs::canonicalize(opened_by(&discovered))?)
}

/// The folder that holds `repo`'s `.git`, or the git directory itself where it has
/// another name, as a bare repository's has. A working tree `core.worktree` puts
/// elsewhere holds no `.git`, and the window cannot open the repository from there.
fn opened_by(repo: &git2::Repository) -> &Path {
    let git_dir = repo.path();

    match repo.workdir() {
        Some(tree) if tree.join(".git").exists() => tree,
        _ if git_dir.ends_with(".git") => git_dir.parent().unwrap_or(git_dir),
        _ => git_dir,
    }
}
