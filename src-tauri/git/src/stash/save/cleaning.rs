use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use git2::{Blob, Index, IndexEntry, MergeFileInput, Repository, Status, Tree};

use crate::error::{Code, TrunkError};
use crate::git_path::display_git_path;
use crate::index_entry::index_entry;
use crate::staging::{DiscardBatch, EmptyParent};
use crate::status;
use crate::working_text::needs_users_git;

const FILE_TYPE_BITS: u32 = 0o170_000;
const REGULAR_FILE: u32 = 0o100_000;
const SUBMODULE: u32 = 0o160_000;

/// What takes the staged changes out of the working tree and keeps every unstaged edit.
pub(super) struct Cleaning<'a> {
    files: DiscardBatch<'a>,
    /// What each file of `restored` goes back to.
    source: Index,
    restored: Vec<&'a Path>,
    removed: Vec<&'a Path>,
}

impl<'a> Cleaning<'a> {
    /// Works out what to do for the paths `staged` names, touching nothing. `work` keeps
    /// the files it makes out of the user's object database.
    pub(super) fn plan(
        work: &'a Repository,
        head: &Tree,
        staged: &'a [PathBuf],
    ) -> Result<Self, TrunkError> {
        let files = DiscardBatch::inspect(work, staged.iter().map(PathBuf::as_path))?;
        files.refuse_blocked()?;

        let index = work.index()?;
        let edited = edited_since_staged(work)?;
        let mut plan = Self {
            files,
            source: Index::new()?,
            restored: Vec::new(),
            removed: Vec::new(),
        };
        let mut inseparable = BTreeSet::new();
        for path in staged {
            let file = StagedFile {
                path,
                head: entry_in(head, path)?,
                staged: index.get_path(path, 0),
            };
            let Some(edit) = edited.get(path.as_os_str().as_encoded_bytes()) else {
                plan.put_back(file)?;
                continue;
            };

            match file.with_only_the_unstaged_edit(work, *edit)? {
                Some(entry) => plan.restore(path, &entry)?,
                None => {
                    inseparable.insert(display_git_path(path.as_os_str().as_encoded_bytes()).0);
                }
            }
        }

        refuse_inseparable(inseparable)?;
        Ok(plan)
    }

    fn put_back(&mut self, file: StagedFile<'a>) -> Result<(), TrunkError> {
        if let Some(head) = &file.head {
            if head.mode == SUBMODULE {
                return Err(TrunkError::new(
                    Code::Unsupported,
                    format!(
                        "Trunk cannot stash the submodule {}. Unstage it, then stash.",
                        display_git_path(&head.path).0
                    ),
                ));
            }
            return self.restore(file.path, head);
        }

        // A submodule's folder is a repository of its own, which stays where it is.
        if file.staged.is_some_and(|staged| staged.mode != SUBMODULE) {
            self.removed.push(file.path);
        }

        Ok(())
    }

    fn restore(&mut self, path: &'a Path, entry: &IndexEntry) -> Result<(), TrunkError> {
        self.source.add(entry)?;
        self.restored.push(path);

        Ok(())
    }

    /// A file saved since the plan was made is left as it is, and stops the rest.
    pub(super) fn carry_out(mut self) -> Result<(), TrunkError> {
        // A folder of new files may stand where HEAD has a file.
        for path in self.removed {
            self.files
                .remove_untracked(path, EmptyParent::Remove)
                .map_err(|error| {
                    TrunkError::new(
                        Code::IoError,
                        format!("Cannot remove {}: {error}", path.display()),
                    )
                })?;
        }

        self.files.restore_from(&mut self.source, &self.restored)
    }
}

/// Each file with an unstaged change, by its path, with what kind of change it is.
fn edited_since_staged(work: &Repository) -> Result<HashMap<Vec<u8>, Status>, TrunkError> {
    let entries = status::Entries::read(work, &mut status::dirty_status_options())?;

    Ok(entries
        .iter()
        .map(|entry| (entry.path_bytes().to_vec(), entry.status()))
        .filter(|(_, status)| status.intersects(status::UNSTAGED_BITS))
        .collect())
}

fn entry_in(tree: &Tree, path: &Path) -> Result<Option<IndexEntry>, TrunkError> {
    match tree.get_path(path) {
        Ok(entry) => Ok(Some(index_entry(
            path.as_os_str().as_encoded_bytes(),
            entry.id(),
            entry.filemode().cast_unsigned(),
        ))),
        Err(error) if error.code() == git2::ErrorCode::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn refuse_inseparable(files: BTreeSet<String>) -> Result<(), TrunkError> {
    if files.is_empty() {
        return Ok(());
    }

    let files = Vec::from_iter(files).join(", ");
    Err(TrunkError::new(
        Code::CannotSeparateChanges,
        format!(
            "Cannot separate staged and unstaged changes in {files}. Commit or discard the unstaged changes to these files, then stash."
        ),
    ))
}

/// A path the index stages over HEAD, `None` on a side that has no file there.
struct StagedFile<'a> {
    path: &'a Path,
    head: Option<IndexEntry>,
    staged: Option<IndexEntry>,
}

impl StagedFile<'_> {
    /// Undoes the staged edit by merging HEAD into the working tree's file with the staged
    /// content as their ancestor. `None` when the two edits overlap, or when a side has no
    /// text to merge.
    fn with_only_the_unstaged_edit(
        &self,
        work: &Repository,
        edit: Status,
    ) -> Result<Option<IndexEntry>, TrunkError> {
        let (Some(head), Some(staged)) = (&self.head, &self.staged) else {
            return Ok(None);
        };
        if edit.contains(Status::WT_DELETED) || needs_users_git(work, self.path)? {
            return Ok(None);
        }
        let Some(edited) = as_git_stores_it(work, self.path)? else {
            return Ok(None);
        };

        let (Some(ancestor), Some(ours), Some(theirs)) =
            (text(work, staged)?, text(work, &edited)?, text(work, head)?)
        else {
            return Ok(None);
        };

        let merged = git2::merge_file(
            MergeFileInput::new().content(ancestor.content()),
            MergeFileInput::new().content(ours.content()),
            MergeFileInput::new().content(theirs.content()),
            None,
        )?;
        if !merged.is_automergeable() {
            return Ok(None);
        }

        let id = work.blob(merged.content())?;
        let mode = if edited.mode == staged.mode {
            head.mode
        } else {
            edited.mode
        };
        Ok(Some(index_entry(&head.path, id, mode)))
    }
}

/// The working tree's file at `path` as staging it would, or `None` where it is not a
/// file git can stage.
fn as_git_stores_it(work: &Repository, path: &Path) -> Result<Option<IndexEntry>, TrunkError> {
    let mut index = work.index()?;
    index.add_path(path)?;

    Ok(index.get_path(path, 0))
}

/// What `entry` holds, or `None` where it is a link, a submodule or a binary file.
fn text<'r>(work: &'r Repository, entry: &IndexEntry) -> Result<Option<Blob<'r>>, TrunkError> {
    if entry.mode & FILE_TYPE_BITS != REGULAR_FILE {
        return Ok(None);
    }
    let blob = work.find_blob(entry.id)?;

    Ok((!blob.is_binary()).then_some(blob))
}
