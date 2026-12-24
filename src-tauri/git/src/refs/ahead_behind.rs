use std::collections::{HashMap, HashSet};

use git2::{Oid, Repository};

use crate::error::TrunkError;
use crate::graph::grafts::GraftMemo;

/// How far apart each branch and its upstream were when last listed.
///
/// Counting them walks every commit between the two, so a branch thousands of commits
/// behind costs its walk on every listing unless the count is remembered.
#[derive(Debug, Default)]
pub struct AheadBehindMemo(GraftMemo<HashMap<Tips, AheadBehind>>);

/// The commits a branch and its upstream point at, which settle the count between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Tips {
    pub(super) branch: Oid,
    pub(super) upstream: Oid,
}

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct AheadBehind {
    pub(super) ahead: usize,
    pub(super) behind: usize,
}

impl AheadBehindMemo {
    /// The count for each of `pairs`, but for one whose commits will not read. The counts
    /// for any other pair are forgotten.
    pub(super) fn count(
        &self,
        repo: &Repository,
        pairs: &HashSet<Tips>,
    ) -> Result<HashMap<Tips, AheadBehind>, TrunkError> {
        let recalled = self.0.recall(repo);
        let mut counts: HashMap<Tips, AheadBehind> = recalled
            .read()
            .into_iter()
            .flatten()
            .filter(|(tips, _)| pairs.contains(tips))
            .map(|(tips, count)| (*tips, *count))
            .collect();

        if counts.len() < pairs.len() {
            let objects = Repository::open(repo.path())?;
            for tips in pairs {
                if !counts.contains_key(tips)
                    && let Ok((ahead, behind)) =
                        objects.graph_ahead_behind(tips.branch, tips.upstream)
                {
                    counts.insert(*tips, AheadBehind { ahead, behind });
                }
            }
        }

        self.0.keep(repo, recalled, counts.clone());

        Ok(counts)
    }
}
