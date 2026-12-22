//! The diffs that read the working tree, whose files another program can rewrite
//! while they are being read.

mod read_into_memory;

use git2::{Diff, DiffOptions, Repository, Tree};

use crate::error::TrunkError;

/// What the working tree holds that the index does not.
///
/// # Errors
///
/// Returns the git error when the index or the working tree will not read.
pub fn index_to_working_tree<'r>(
    repo: &'r Repository,
    options: &mut DiffOptions,
) -> Result<Diff<'r>, TrunkError> {
    read_into_memory::register()?;

    #[expect(clippy::disallowed_methods, reason = "the filter is registered above")]
    Ok(repo.diff_index_to_workdir(None, Some(options))?)
}

/// What the working tree holds that `tree` does not, or everything it holds when
/// there is no tree.
///
/// # Errors
///
/// Returns the git error when the tree or the working tree will not read.
pub fn tree_to_working_tree<'r>(
    repo: &'r Repository,
    tree: Option<&Tree<'_>>,
    options: &mut DiffOptions,
) -> Result<Diff<'r>, TrunkError> {
    read_into_memory::register()?;

    #[expect(clippy::disallowed_methods, reason = "the filter is registered above")]
    Ok(repo.diff_tree_to_workdir(tree, Some(options))?)
}

#[cfg(test)]
mod tests;
