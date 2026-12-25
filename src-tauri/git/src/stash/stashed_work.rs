use std::collections::HashSet;
use std::path::PathBuf;

use git2::{Delta, Diff, Index, IndexEntry, Repository, Tree};

use super::{changed_paths, would_overwrite};
use crate::commit_id::CommitId;
use crate::error::TrunkError;
use crate::git_path::{display_git_path, git_path};
use crate::tree_entry;

/// What a stash holds: the tracked files as they were, the commit they were changed from,
/// and the files that commit did not have when the stash took those too.
pub(super) struct StashedWork<'r> {
    base: Tree<'r>,
    tracked: Tree<'r>,
    untracked: Vec<IndexEntry>,
}

/// HEAD's files with the stash's changes merged in.
pub(super) struct Restored {
    pub(super) files: Index,
    /// The tracked files HEAD did not have when they were stashed.
    pub(super) added: Vec<PathBuf>,
    pub(super) untracked: Vec<PathBuf>,
}

impl<'r> StashedWork<'r> {
    pub(super) fn of(repo: &'r Repository, oid: CommitId) -> Result<Self, git2::Error> {
        let stash = repo.find_commit(oid.oid())?;
        let mut untracked = Index::new()?;
        if stash.parent_count() > 2 {
            untracked.read_tree(&stash.parent(2)?.tree()?)?;
        }

        Ok(Self {
            base: stash.parent(0)?.tree()?,
            tracked: stash.tree()?,
            untracked: untracked.iter().collect(),
        })
    }

    pub(super) fn paths(&self, repo: &Repository) -> Result<HashSet<PathBuf>, TrunkError> {
        let mut paths: HashSet<_> = changed_paths(&self.changes(repo)?).into_iter().collect();
        for entry in &self.untracked {
            paths.insert(git_path(&entry.path)?.to_owned());
        }

        Ok(paths)
    }

    pub(super) fn merged_into(
        &self,
        repo: &Repository,
        head: &Tree<'_>,
    ) -> Result<Restored, TrunkError> {
        let mut restored = Restored {
            files: repo.merge_trees(&self.base, head, &self.tracked, None)?,
            added: self
                .changes(repo)?
                .deltas()
                .filter(|delta| delta.status() == Delta::Added)
                .filter_map(|delta| Some(delta.new_file().path()?.to_owned()))
                .collect(),
            untracked: Vec::new(),
        };
        let mut blocked = Vec::new();
        for entry in &self.untracked {
            let path = git_path(&entry.path)?;
            let committed = tree_entry::at(head, path)?;
            if committed.is_some_and(|committed| committed.id() == entry.id) {
                continue;
            }

            if tree_entry::is_taken(head, path)? {
                blocked.push(display_git_path(&entry.path).0);
            } else {
                restored.files.add(entry)?;
                restored.untracked.push(path.to_owned());
            }
        }

        if blocked.is_empty() {
            Ok(restored)
        } else {
            Err(would_overwrite(&blocked))
        }
    }

    fn changes<'a>(&self, repo: &'a Repository) -> Result<Diff<'a>, git2::Error> {
        repo.diff_tree_to_tree(Some(&self.base), Some(&self.tracked), None)
    }
}
