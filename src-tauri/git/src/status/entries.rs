use std::collections::HashSet;

use git2::{Index, Repository, Status, StatusEntry, StatusOptions, Statuses};

use crate::error::TrunkError;
use crate::git_path::git_path;
use crate::intent_to_add;
use crate::sparse_checkout;
use crate::status::{Change, ChangedFile};

/// The files whose status differs, as git reports them. libgit2 also reports each file a
/// sparse checkout leaves out of the working tree, as deleted, and each one
/// [`intent_to_add`] marks, as staged.
pub struct Entries<'r> {
    statuses: Statuses<'r>,
    index: Index,
    marked: HashSet<Vec<u8>>,
}

pub struct Entry<'e> {
    libgit2: StatusEntry<'e>,
    status: Status,
}

impl<'r> Entries<'r> {
    /// # Errors
    ///
    /// Returns the git error when the index or the working tree will not read.
    pub fn read(repo: &'r Repository, options: &mut StatusOptions) -> Result<Self, TrunkError> {
        #[expect(
            clippy::disallowed_methods,
            reason = "iter drops what git would not report"
        )]
        let statuses = repo.statuses(Some(options))?;

        let index = repo.index()?;

        Ok(Self {
            statuses,
            marked: intent_to_add::marked(&index),
            index,
        })
    }

    pub fn iter(&self) -> impl Iterator<Item = Entry<'_>> {
        self.statuses
            .iter()
            .map(|libgit2| Entry {
                status: self.as_git_reports(&libgit2),
                libgit2,
            })
            .filter(|entry| entry.status != Status::CURRENT)
    }

    /// The files that differ from the index, conflicted ones included.
    pub(super) fn unstaged(&self) -> Vec<ChangedFile> {
        let mut unstaged: Vec<_> = self.iter().filter_map(|entry| entry.unstaged()).collect();
        if self.marked.is_empty() {
            return unstaged;
        }

        // libgit2 finds nothing to list in a marked file that is empty.
        let mut unlisted = self.marked.clone();
        for file in &unstaged {
            unlisted.remove(file.path.as_bytes());
        }
        unstaged.extend(unlisted.into_iter().map(|path| ChangedFile {
            path: path.into(),
            old_path: None,
            change: Change::New,
        }));
        unstaged.sort_by(|a, b| a.path.cmp(&b.path));

        unstaged
    }

    fn as_git_reports(&self, entry: &StatusEntry<'_>) -> Status {
        let status = entry.status();
        if self.marked.contains(entry.path_bytes()) {
            return if status.contains(Status::WT_DELETED) {
                Status::WT_DELETED
            } else {
                Status::WT_NEW
            };
        }

        let left_out = status.contains(Status::WT_DELETED)
            && git_path(entry.path_bytes())
                .is_ok_and(|path| sparse_checkout::leaves_out(&self.index, path));
        if left_out {
            return status.difference(Status::WT_DELETED);
        }

        status
    }
}

impl Entry<'_> {
    #[must_use]
    pub const fn status(&self) -> Status {
        self.status
    }

    #[must_use]
    pub fn path_bytes(&self) -> &[u8] {
        self.libgit2.path_bytes()
    }

    fn unstaged(&self) -> Option<ChangedFile> {
        let mut file = ChangedFile::of(&self.libgit2.index_to_workdir()?)?;
        if self.status == Status::WT_NEW {
            file.change = Change::New;
        }

        Some(file)
    }
}
