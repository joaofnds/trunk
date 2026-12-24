//! Discarding a change without losing a save the user makes meanwhile.

mod batch;
#[cfg(unix)]
mod checkout;
mod destination;
mod directories;
mod entry;
#[cfg(target_os = "macos")]
mod macos;
mod paths;
mod same_file;

pub(crate) use batch::{DiscardBatch, EmptyParent};
pub(super) use directories::working_tree;
pub(super) use entry::Entry;
pub use paths::{discard_all, discard_paths};

use std::io;
use std::path::Path;

use cap_std::fs::Dir;
use git2::{Delta, Diff, Patch, Repository};

use super::lines::stale_hunk;
use crate::error::{Code, TrunkError};
use destination::Destination;
use same_file::stable_during_diff;

pub(super) fn apply_selection(
    repo: &Repository,
    root: &Dir,
    path: &Path,
    original: Result<Entry<'_>, TrunkError>,
    shown: Patch<'_>,
    change: &Diff<'_>,
) -> Result<(), TrunkError> {
    let target_mode = shown.delta().old_file().mode();
    let removed = shown.delta().status() == Delta::Deleted;
    #[cfg(unix)]
    let expected = shown.delta().new_file().id();
    drop(shown);

    let destination = Destination::inspect(root, path, Some(target_mode.into())).map_err(failed)?;
    let stale = || stale_hunk(path.as_os_str().as_encoded_bytes());
    if removed {
        if destination.before.is_some() || original.is_ok() {
            return Err(stale());
        }
    } else {
        let entry = original?;
        if !destination
            .before
            .as_ref()
            .is_some_and(|now| stable_during_diff(&entry.before, now))
        {
            return Err(stale());
        }
    }

    #[cfg(unix)]
    {
        checkout::apply_selection(repo, root, destination, expected, change)
    }
    #[cfg(windows)]
    super::lines::apply(repo, change, git2::ApplyLocation::WorkDir)
}

fn failed(error: io::Error) -> TrunkError {
    TrunkError::new(Code::LineApplyFailed, error.to_string())
}

#[cfg(all(test, unix))]
mod tests;
