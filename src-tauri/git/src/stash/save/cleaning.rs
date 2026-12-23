use std::collections::BTreeSet;
use std::path::Path;

use super::step::Step;
use crate::error::{Code, TrunkError};
use crate::git_path::git_path;
use crate::repository::display_git_path;
use crate::status;

/// Works out how to take the staged changes out of the working tree, touching nothing.
pub(super) struct Cleaning<'a> {
    pub(super) repo: &'a git2::Repository,
    pub(super) workdir: &'a Path,
    pub(super) index: &'a git2::Index,
    pub(super) head_tree: &'a git2::Tree<'a>,
}

impl Cleaning<'_> {
    pub(super) fn plan(&self) -> Result<Vec<Step>, TrunkError> {
        let mut options = status::dirty_status_options();
        let entries = status::Entries::read(self.repo, &mut options)?;
        let mut steps = Vec::new();
        let mut inseparable = BTreeSet::new();

        for entry in entries.iter() {
            let found = entry.status();
            if !found.intersects(status::STAGED_BITS) {
                continue;
            }

            let path = git_path(entry.path_bytes())?;
            if !found.intersects(status::UNSTAGED_BITS) {
                steps.push(self.back_to_head(path)?);
            } else if let Some(step) = self.keeping_the_unstaged_edit(path) {
                steps.push(step);
            } else {
                inseparable.insert(display_git_path(entry.path_bytes()).0);
            }
        }

        if inseparable.is_empty() {
            return Ok(steps);
        }

        let files = Vec::from_iter(inseparable).join(", ");
        Err(TrunkError::new(
            Code::CannotSeparateChanges,
            format!(
                "Cannot separate staged and unstaged changes in {files}. Commit or discard the unstaged changes to these files, then stash."
            ),
        ))
    }

    fn back_to_head(&self, path: &Path) -> Result<Step, TrunkError> {
        let entry = match self.head_tree.get_path(path) {
            Ok(entry) => entry,
            Err(error) if error.code() == git2::ErrorCode::NotFound => {
                return Ok(Step::Delete {
                    path: path.to_path_buf(),
                });
            }
            Err(error) => return Err(error.into()),
        };

        let blob = entry
            .to_object(self.repo)?
            .into_blob()
            .map_err(|_| TrunkError::new(Code::GitError, "HEAD tree entry is not a blob"))?;
        Ok(Step::Write {
            path: path.to_path_buf(),
            content: blob.content().to_vec(),
            mode: entry.filemode().cast_unsigned(),
        })
    }

    /// Undoes the staged edit by merging HEAD into the worktree's file with the staged
    /// content as their ancestor. `None` when the two edits overlap, or when one of the
    /// three sides has no such file.
    fn keeping_the_unstaged_edit(&self, path: &Path) -> Option<Step> {
        let staged = self.repo.find_blob(self.index.get_path(path, 0)?.id).ok()?;
        let worktree = std::fs::read(self.workdir.join(path)).ok()?;
        let head_entry = self.head_tree.get_path(path).ok()?;
        let head = head_entry.to_object(self.repo).ok()?.into_blob().ok()?;

        let mut ancestor = git2::MergeFileInput::new();
        ancestor.content(staged.content()).path(path);
        let mut ours = git2::MergeFileInput::new();
        ours.content(&worktree).path(path);
        let mut theirs = git2::MergeFileInput::new();
        theirs.content(head.content()).path(path);

        let merged = git2::merge_file(&ancestor, &ours, &theirs, None).ok()?;
        merged.is_automergeable().then(|| Step::Write {
            path: path.to_path_buf(),
            content: merged.content().to_vec(),
            mode: head_entry.filemode().cast_unsigned(),
        })
    }
}
