use git2::{Oid, Repository};

use crate::error::TrunkError;
use crate::oid_map::OidSet;
use crate::stash::{self, Stash};

/// The stashes a capture found.
pub(super) struct Stashes {
    /// Every one of them, in the order git lists them.
    pub(super) all: Vec<Stash>,
    /// Those that join the walk. One does only once every object the walk will reach
    /// through it reads back, because the walk fails as a unit: skipping an unreadable
    /// stash costs that stash its row, and letting it through costs the whole graph.
    pub(super) walkable: Vec<Oid>,
    /// The walkable stashes' parents past the first, which are the index tree, and the
    /// untracked tree when it was stashed with `INCLUDE_UNTRACKED`. The walk reaches them
    /// through the stash, and they are no rows of their own.
    pub(super) internals: OidSet,
}

impl Stashes {
    /// Every stash is listed from `repo`, and each one's commits are read from `objects`.
    pub(super) fn read(repo: &mut Repository, objects: &Repository) -> Result<Self, TrunkError> {
        let all = stash::list(repo)?;

        let mut walkable = Vec::new();
        let mut internals = OidSet::default();
        for stash in &all {
            let stash = stash.oid.oid();
            let Ok(commit) = objects.find_commit(stash) else {
                continue;
            };

            let parents: Vec<Oid> = commit.parent_ids().collect();
            if parents.iter().any(|&p| objects.find_commit(p).is_err()) {
                continue;
            }

            internals.extend(parents.iter().skip(1));
            walkable.push(stash);
        }

        Ok(Self {
            all,
            walkable,
            internals,
        })
    }

    pub(super) fn oids(&self) -> impl Iterator<Item = Oid> {
        self.all.iter().map(|stash| stash.oid.oid())
    }
}

#[cfg(test)]
mod tests;
