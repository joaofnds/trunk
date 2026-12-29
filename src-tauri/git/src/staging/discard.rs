mod batch;
#[cfg(unix)]
mod checkout;
mod destination;
mod directories;
mod entry;
#[cfg(target_os = "macos")]
mod macos;
mod paths;
mod recorded_size;
mod reverted_file;
mod same_file;

pub(crate) use batch::{DiscardBatch, EmptyParent};
pub(super) use directories::working_tree;
pub(super) use entry::Entry;
pub use paths::{discard_all, discard_paths};

use std::io;
use std::path::Path;

use cap_std::fs::Dir;
use git2::{Patch, Repository};

use super::selected_lines::{SelectedLines, stale_hunk};
use crate::error::{Code, TrunkError};
use crate::git_path::GitPath;
use destination::Destination;
use reverted_file::RevertedFile;
use same_file::stable_during_diff;

pub(super) fn revert_lines(
    repo: &Repository,
    root: &Dir,
    path: &Path,
    original: Result<Entry<'_>, TrunkError>,
    shown: Patch<'_>,
    selected: &SelectedLines,
) -> Result<(), TrunkError> {
    let staged = shown.delta().old_file();
    let (staged_id, staged_mode) = (staged.id(), staged.mode());
    let edited = shown.delta().new_file();
    let edited_id = edited.exists().then(|| edited.id());
    drop(shown);

    let destination = Destination::inspect(root, path, Some(staged_mode.into())).map_err(failed)?;
    let stale = || stale_hunk(&path.into());
    let reverted = if let Some(edited) = edited_id {
        let entry = original?;
        if !destination
            .before
            .as_ref()
            .is_some_and(|now| stable_during_diff(&entry.before, now))
        {
            return Err(stale());
        }

        RevertedFile::of_edited(repo, path, edited, selected)?
    } else {
        if destination.before.is_some() || original.is_ok() {
            return Err(stale());
        }

        RevertedFile::of_deleted(repo, path, staged_mode, selected)?
    };

    #[cfg(unix)]
    checkout::write_reverted(root, destination, &reverted)?;
    #[cfg(windows)]
    reverted.check_out(repo)?;

    if reverted.entry.id != staged_id {
        return Ok(());
    }

    recorded_size::forget_outdated(repo, root, &[path])
}

/// Git showed a file at `path`, so one that is gone or is something else now has changed,
/// where one Trunk may not read has not.
fn changed_or_refused(path: &GitPath, error: io::Error) -> TrunkError {
    if error.kind() == io::ErrorKind::PermissionDenied {
        failed(error)
    } else {
        stale_hunk(path)
    }
}

fn failed(error: io::Error) -> TrunkError {
    TrunkError::new(Code::LineApplyFailed, error.to_string())
}

#[cfg(all(test, unix))]
mod tests;
