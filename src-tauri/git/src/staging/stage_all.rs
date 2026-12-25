use std::collections::HashSet;
use std::path::{Path, PathBuf};

use git2::{Index, IndexAddOption, Repository};

use super::paths::add_path;
use super::user_converted;
use crate::error::TrunkError;
use crate::git_path::index_name;
use crate::index_change::change_index;
use crate::sparse_checkout;
use crate::users_git::UsersGit;

/// What libgit2 does with a path after asking about it.
const ADD: i32 = 0;
const SKIP: i32 = 1;
const ABORT: i32 = -1;

/// Stage every change in the working tree, untracked files included.
///
/// A conflicted file stays conflicted: marking one resolved is its own step, which checks
/// the file for conflict markers first. A file a sparse checkout leaves out stays staged as
/// it was.
///
/// # Errors
///
/// Returns `stage_failed` when the user's git refuses a file only it can convert, and
/// the git error when the index will not update.
pub fn stage_all(repo: &Repository, users_git: UsersGit) -> Result<(), TrunkError> {
    change_index(repo, |index| {
        let user_converted = add_what_libgit2_converts(repo, index)?;
        user_converted::add(repo, index, &user_converted, users_git)
    })
}

/// Adds every change to `index` but those only the user's git can convert, and returns
/// their paths.
fn add_what_libgit2_converts(
    repo: &Repository,
    index: &mut Index,
) -> Result<Vec<PathBuf>, TrunkError> {
    let conflicted = conflicted_paths(index)?;
    let left_out = sparse_checkout::left_out(index);
    let mut user_converted = Vec::new();
    let mut nested_repositories = Vec::new();
    let mut unreadable = None;
    let mut choose = |file: &Path, _: &[u8]| {
        let name = file.as_os_str().as_encoded_bytes();
        if conflicted.contains(name) || left_out.contains(name) {
            return SKIP;
        }
        // libgit2 offers a repository nested in this one under a name it then refuses.
        if name.ends_with(b"/") {
            nested_repositories.push(file.to_path_buf());
            return SKIP;
        }

        match user_converted::is_at(repo, file) {
            Ok(false) => ADD,
            Ok(true) => {
                user_converted.push(file.to_path_buf());
                SKIP
            }
            Err(error) => {
                unreadable = Some(error);
                ABORT
            }
        }
    };

    let added = index.add_all(
        std::iter::once(&"*"),
        IndexAddOption::DEFAULT,
        Some(&mut choose),
    );
    if let Some(error) = unreadable {
        return Err(error);
    }
    added?;

    for nested in nested_repositories {
        add_path(index, index_name(&nested))?;
    }

    Ok(user_converted)
}

/// Every path the index holds a conflict for, whichever side names it.
fn conflicted_paths(index: &Index) -> Result<HashSet<Vec<u8>>, TrunkError> {
    let mut paths = HashSet::new();
    for conflict in index.conflicts()? {
        let conflict = conflict?;
        for entry in [conflict.ancestor, conflict.our, conflict.their]
            .into_iter()
            .flatten()
        {
            paths.insert(entry.path);
        }
    }

    Ok(paths)
}

#[cfg(test)]
mod tests;
