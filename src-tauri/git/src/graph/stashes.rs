use git2::{Oid, Repository};

use crate::error::TrunkError;
use crate::oid_map::OidSet;
use crate::stash::{self, Stash};

pub(super) struct Stashes {
    pub(super) all: Vec<Stash>,
    /// The walk fails as a unit, so letting one unreadable stash through costs the whole
    /// graph, and skipping it costs that stash its row.
    pub(super) walkable: Vec<Oid>,
    /// The walk reaches these through the stash, and they are no rows of their own.
    pub(super) internals: OidSet,
}

impl Stashes {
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
