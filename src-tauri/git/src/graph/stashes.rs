use std::collections::HashSet;

use git2::{Oid, Repository};

/// The stashes a capture found.
pub(super) struct Stashes {
    /// Every one of them, in the order git lists them.
    pub(super) all: Vec<Oid>,
    /// Those that join the walk. One does only once every object the walk will reach
    /// through it reads back, because the walk fails as a unit: skipping an unreadable
    /// stash costs that stash its row, and letting it through costs the whole graph.
    pub(super) walkable: Vec<Oid>,
    /// The walkable stashes' parents past the first, which are the index tree, and the
    /// untracked tree when it was stashed with `INCLUDE_UNTRACKED`. The walk reaches them
    /// through the stash, and they are no rows of their own.
    pub(super) internals: HashSet<Oid>,
}

impl Stashes {
    /// Every stash is listed from `repo`, and each one's commits are read from `objects`. A
    /// stash log that will not read lists none, so the rest of the graph still shows.
    pub(super) fn read(repo: &mut Repository, objects: &Repository) -> Self {
        let mut all = Vec::new();
        let _ = repo.stash_foreach(|_index, _name, oid| {
            all.push(*oid);
            true
        });

        let mut walkable = Vec::new();
        let mut internals = HashSet::new();
        for &stash in &all {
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

        Self {
            all,
            walkable,
            internals,
        }
    }
}
