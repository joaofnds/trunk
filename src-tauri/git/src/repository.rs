use crate::error::{Code, TrunkError};

/// The name the repository's commits are signed with, `user.name` read
/// through its whole config chain, or `None` when no level sets it. The review
/// shows the reviewer's initials from it.
///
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

/// The Git directory all the repository's worktrees share, by the path it resolves to,
/// so every worktree names the one they hold in common the same way.
///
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

/// A second handle on `repo` and its working tree that keeps every object it writes in
/// memory, for work whose drafts do not belong in the user's object database.
///
/// # Errors
///
/// Returns `bare_repo` for a repository with no working tree, and the git error when it
/// will not open again.
pub(crate) fn writing_in_memory(repo: &git2::Repository) -> Result<git2::Repository, TrunkError> {
    let workdir = repo
        .workdir()
        .ok_or_else(|| TrunkError::new(Code::BareRepo, "The repository has no working tree"))?;
    let second = git2::Repository::open(repo.path())?;
    second.set_workdir(workdir, false)?;
    second.odb()?.add_new_mempack_backend(1000)?;

    Ok(second)
}

/// Check that `path` is a repository this build can open.
///
/// # Errors
///
/// Returns `not_a_git_repo` carrying git's own message when it is not.
pub fn validate_and_open(path: &std::path::Path) -> Result<(), TrunkError> {
    git2::Repository::open(path)
        .map_err(|e| TrunkError::new(Code::NotAGitRepo, e.message().to_owned()))?;
    Ok(())
}

/// The working tree a folder lies inside, found as git finds it from there, and
/// `None` when the folder is a repository's root itself or lies in no repository.
///
/// The tree is named through the folder's own path where one of its parents is the
/// tree, so a repository the user reached through a link opens under the path they
/// already know it by.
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
