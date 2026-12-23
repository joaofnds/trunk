//! What the repository as it stands during one pass says about an anchor.

use crate::reviewdb::minted::Provenance;
use crate::snapshot::{in_memory_workdir_tree_oid, tree_matches_index};
use std::cell::OnceCell;
use std::path::Path;
use trunk_git::blob_reader::{WorkingTreeFile, read_working_tree_file_without_links};
use trunk_git::error::TrunkError;

/// Where a thread's anchor oid stands against the repository right now.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(super) enum SnapshotStanding {
    /// A snapshot capturing what the repo would capture now.
    Current,
    /// A snapshot of a state the repo has moved past.
    Superseded,
    /// An oid this repository holds no commit for. Collection is the cause in
    /// practice, but the check cannot tell that from an oid naming a tree, a
    /// blob, or an object this repo never held. Either way the code the thread
    /// was written against is unreachable, so this is the most stale a thread
    /// can be. A commit that is present and will not read is not this, and fails
    /// the pass.
    Collected,
    /// A real commit, which never goes stale. Also where an oid that will not
    /// parse lands: a corrupt row is not a collected object, and reporting
    /// unrecoverable code for a malformed record would point the same dangerous
    /// way `Collected` exists to fix.
    NotASnapshot,
}

/// The repository during one pass. Nothing here may write or freshen repository data.
pub(super) struct Checkout<'a> {
    repo: git2::Repository,
    path: &'a Path,
    workdir_tree: OnceCell<git2::Oid>,
}

enum Anchor<'repo> {
    Snapshot(git2::Commit<'repo>),
    /// Anything else, which the refs alone decide.
    Other(SnapshotStanding),
}

impl<'a> Checkout<'a> {
    pub(super) fn open(path: &'a Path) -> Result<Self, TrunkError> {
        Ok(Self {
            repo: git2::Repository::open(path)?,
            path,
            workdir_tree: OnceCell::new(),
        })
    }

    /// A snapshot commit's tree is the tree it captured, so it is current exactly
    /// while that tree equals one of the two the repo would capture now.
    pub(super) fn standing_of(
        &self,
        oid: &str,
        provenance: Provenance,
    ) -> Result<SnapshotStanding, TrunkError> {
        let snapshot = match self.anchor(oid, provenance)? {
            Anchor::Snapshot(commit) => commit,
            Anchor::Other(standing) => return Ok(standing),
        };

        let tree = snapshot.tree()?;
        if tree_matches_index(&self.repo, &tree)? || tree.id() == self.workdir_tree()? {
            return Ok(SnapshotStanding::Current);
        }

        Ok(SnapshotStanding::Superseded)
    }

    /// As [`standing_of`](Self::standing_of), or `None` for a snapshot, whose standing
    /// takes a look at the working tree.
    pub(super) fn standing_at_the_refs(
        &self,
        oid: &str,
        provenance: Provenance,
    ) -> Result<Option<SnapshotStanding>, TrunkError> {
        Ok(match self.anchor(oid, provenance)? {
            Anchor::Snapshot(_) => None,
            Anchor::Other(standing) => Some(standing),
        })
    }

    /// A working file's text, refusing a link at every component of its path, since
    /// that path is stored text. A file that is missing or not text reads as absent,
    /// which marks its pin stale.
    pub(super) fn text_of(&self, file_path: &str) -> Option<String> {
        match read_working_tree_file_without_links(&self.repo, file_path).ok()? {
            WorkingTreeFile::Binary { .. } => None,
            WorkingTreeFile::Text(bytes) => String::from_utf8(bytes).ok(),
        }
    }

    fn anchor(&self, oid: &str, provenance: Provenance) -> Result<Anchor<'_>, TrunkError> {
        let Ok(oid) = git2::Oid::from_str(oid) else {
            return Ok(Anchor::Other(SnapshotStanding::NotASnapshot));
        };

        match self.repo.find_commit(oid) {
            Ok(commit) if provenance.names_a_snapshot(&commit) => Ok(Anchor::Snapshot(commit)),
            Ok(_) => Ok(Anchor::Other(SnapshotStanding::NotASnapshot)),
            Err(absent) if absent.code() == git2::ErrorCode::NotFound => {
                Ok(Anchor::Other(SnapshotStanding::Collected))
            }
            Err(unreadable) => Err(unreadable.into()),
        }
    }

    /// The tree the working files would make, built once for the pass because it
    /// hashes them.
    fn workdir_tree(&self) -> Result<git2::Oid, TrunkError> {
        if let Some(tree) = self.workdir_tree.get() {
            return Ok(*tree);
        }

        let tree = in_memory_workdir_tree_oid(self.path)?;
        Ok(*self.workdir_tree.get_or_init(|| tree))
    }
}
