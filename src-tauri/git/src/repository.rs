use std::path::Path;

use crate::error::{Code, TrunkError};

/// # Errors
///
/// Returns the git error when the config will not load.
pub fn user_name(repo: &git2::Repository) -> Result<Option<String>, TrunkError> {
    let config = repo.config()?.snapshot()?;
    match config.get_str("user.name") {
        Ok(name) => Ok(Some(name.to_owned())),
        Err(error) if error.code() == git2::ErrorCode::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// # Errors
///
/// Returns `git_error` when the directory does not resolve.
pub fn shared_directory(repo: &git2::Repository) -> Result<std::path::PathBuf, TrunkError> {
    repo.commondir().canonicalize().map_err(|error| {
        TrunkError::new(
            Code::GitError,
            format!("Shared Git directory is unavailable: {error}"),
        )
    })
}

/// # Errors
///
/// Returns `bare_repo` when it has none.
pub(crate) fn working_tree(repo: &git2::Repository) -> Result<&Path, TrunkError> {
    repo.workdir()
        .ok_or_else(|| TrunkError::new(Code::BareRepo, "This repository has no working tree"))
}

pub(crate) fn writing_in_memory(repo: &git2::Repository) -> Result<git2::Repository, TrunkError> {
    let second = git2::Repository::open(repo.path())?;
    second.set_workdir(working_tree(repo)?, false)?;
    second.odb()?.add_new_mempack_backend(1000)?;

    Ok(second)
}

/// # Errors
///
/// Returns `not_a_git_repo` when no repository opens there.
pub fn validate_and_open(path: &std::path::Path) -> Result<git2::Repository, TrunkError> {
    git2::Repository::open(path)
        .map_err(|error| TrunkError::new(Code::NotAGitRepo, why_unopened(path, &error)))
}

fn why_unopened(path: &std::path::Path, error: &git2::Error) -> String {
    if error.code() != git2::ErrorCode::NotFound {
        return error.message().to_owned();
    }

    match path.try_exists() {
        Ok(true) => format!("There is no Git repository in {}", path.display()),
        Ok(false) => format!("There is no folder at {}", path.display()),
        Err(_) => error.message().to_owned(),
    }
}

/// The tree is named through the folder's own path where one of its parents is the tree,
/// so a repository the user reached through a link opens under the path they already know
/// it by.
#[must_use]
pub fn enclosing_repository(path: &std::path::Path) -> Option<std::path::PathBuf> {
    let repo = git2::Repository::discover(path).ok()?;
    let root = std::fs::canonicalize(repo.workdir()?).ok()?;
    let folder = std::fs::canonicalize(path).ok()?;
    if root == folder {
        return None;
    }

    let as_reached = path
        .ancestors()
        .skip(1)
        .find(|parent| std::fs::canonicalize(parent).is_ok_and(|parent| parent == root));

    Some(as_reached.map_or(root, std::path::Path::to_path_buf))
}

#[cfg(test)]
mod tests;
