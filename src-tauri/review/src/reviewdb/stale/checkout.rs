use std::cell::OnceCell;
use std::path::Path;

use trunk_git::commit;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use crate::content_pin;
use crate::reviewdb::minted::Provenance;
use crate::snapshot::{SnapshotKind, index_holds};
use crate::working_files;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(in crate::reviewdb) enum SnapshotStanding {
    Current,
    Superseded,
    /// An oid this repository holds no commit for, whatever became of it. A commit that
    /// is present and will not read is not this, and fails the pass.
    Collected,
    NotASnapshot,
}

impl SnapshotStanding {
    pub(in crate::reviewdb) const fn is_stale(self, code_changed: bool) -> bool {
        code_changed || matches!(self, Self::Superseded | Self::Collected)
    }
}

/// Nothing here may write or freshen repository data.
pub(super) struct Checkout<'a> {
    repo: git2::Repository,
    path: &'a Path,
    working_files: OnceCell<git2::Index>,
}

enum Anchor<'repo> {
    Snapshot(git2::Commit<'repo>),
    Other(SnapshotStanding),
}

impl<'a> Checkout<'a> {
    pub(super) fn open(path: &'a Path) -> Result<Self, TrunkError> {
        Ok(Self {
            repo: git2::Repository::open(path)?,
            path,
            working_files: OnceCell::new(),
        })
    }

    /// A snapshot commit's tree is the tree it captured, so it is current for a file, or
    /// as a whole, while the working tree still reads the same there. Staged work may also
    /// still be in the index alone, under later edits.
    pub(super) fn standing_of(
        &self,
        oid: CommitId,
        provenance: Provenance,
        file_path: Option<&str>,
    ) -> Result<SnapshotStanding, TrunkError> {
        let snapshot = match self.anchor(oid, provenance)? {
            Anchor::Snapshot(commit) => commit,
            Anchor::Other(standing) => return Ok(standing),
        };

        let tree = snapshot.tree()?;
        let may_be_staged = SnapshotKind::of(&snapshot) != Some(SnapshotKind::Workdir);
        if index_holds(&self.repo, self.working_files()?, &tree, file_path)?
            || (may_be_staged && index_holds(&self.repo, &self.repo.index()?, &tree, file_path)?)
        {
            return Ok(SnapshotStanding::Current);
        }

        Ok(SnapshotStanding::Superseded)
    }

    /// `None` for a snapshot, whose standing takes a look at the working tree.
    pub(super) fn standing_at_the_refs(
        &self,
        oid: CommitId,
        provenance: Provenance,
    ) -> Result<Option<SnapshotStanding>, TrunkError> {
        Ok(match self.anchor(oid, provenance)? {
            Anchor::Snapshot(_) => None,
            Anchor::Other(standing) => Some(standing),
        })
    }

    pub(super) fn text_of(&self, file_path: &str) -> Result<Option<String>, TrunkError> {
        content_pin::text_of(&self.repo, file_path)
    }

    fn anchor(&self, oid: CommitId, provenance: Provenance) -> Result<Anchor<'_>, TrunkError> {
        Ok(match commit::find(&self.repo, oid.oid())? {
            Some(commit) if provenance.names_a_snapshot(&commit) => Anchor::Snapshot(commit),
            Some(_) => Anchor::Other(SnapshotStanding::NotASnapshot),
            None => Anchor::Other(SnapshotStanding::Collected),
        })
    }

    fn working_files(&self) -> Result<&git2::Index, TrunkError> {
        if let Some(index) = self.working_files.get() {
            return Ok(index);
        }

        let index = working_files::in_memory(self.path)?;

        Ok(self.working_files.get_or_init(|| index))
    }
}
