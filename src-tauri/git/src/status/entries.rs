use git2::{DiffDelta, Index, Repository, Status, StatusEntry, StatusOptions, Statuses};

use crate::error::TrunkError;
use crate::git_path::git_path;
use crate::sparse_checkout;

/// The files whose status differs, as git reports them. libgit2 also reports each file a
/// sparse checkout leaves out of the working tree, as deleted.
pub struct Entries<'r> {
    statuses: Statuses<'r>,
    index: Index,
}

/// One file's status against the index and HEAD.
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

        Ok(Self {
            statuses,
            index: repo.index()?,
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

    fn as_git_reports(&self, entry: &StatusEntry<'_>) -> Status {
        let status = entry.status();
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

    /// What the working tree changes in the file, or `None` where it changes nothing.
    #[must_use]
    pub(crate) fn unstaged(&self) -> Option<DiffDelta<'_>> {
        self.libgit2.index_to_workdir()
    }
}
