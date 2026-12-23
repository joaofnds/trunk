use std::collections::HashSet;
use std::path::Path;

use git2::{Index, IndexAddOption, Repository};

use crate::error::TrunkError;
use crate::{sparse_checkout, write_gate};

/// Stage every change in the working tree, untracked files included.
///
/// A conflicted file stays conflicted: marking one resolved is its own step, which checks
/// the file for conflict markers first. A file a sparse checkout leaves out stays staged as
/// it was.
///
/// # Errors
///
/// Returns the git error when the index will not update.
pub fn stage_all(repo: &Repository) -> Result<(), TrunkError> {
    write_gate::hold(repo, |repo| {
        let mut index = repo.index()?;
        let conflicted = conflicted_paths(&index)?;
        let left_out = sparse_checkout::left_out(&index);
        let mut skip = |file: &Path, _: &[u8]| {
            let file = file.as_os_str().as_encoded_bytes();
            i32::from(conflicted.contains(file) || left_out.contains(file))
        };

        index.add_all(
            std::iter::once(&"*"),
            IndexAddOption::DEFAULT,
            Some(&mut skip),
        )?;
        index.write()?;

        Ok(())
    })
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
