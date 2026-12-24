//! The run of history a review can be started on.

use git2::{ErrorCode, Oid, Repository, Sort};
use trunk_git::error::{Code, TrunkError};

/// Every commit from `base` up to `tip`, both of them in it.
#[derive(Debug, Clone, Copy)]
pub struct CommitRange {
    pub base: Oid,
    pub tip: Oid,
}

impl CommitRange {
    /// The range's commits, newest first.
    ///
    /// # Errors
    ///
    /// `unrelated_history` when the two ends share no history, `bad_range` when the tip
    /// does not descend from the base, and a `git_*` code when the walk between them fails.
    pub fn commits(self, repo: &Repository) -> Result<Vec<Oid>, TrunkError> {
        let base = repo.find_commit(self.base)?;
        repo.find_commit(self.tip)?;
        self.refuse_unless_descended(repo)?;

        let mut walk = repo.revwalk()?;
        walk.set_sorting(Sort::TOPOLOGICAL | Sort::TIME)?;
        walk.push(self.tip)?;
        for before in base.parent_ids() {
            walk.hide(before)?;
        }

        Ok(walk.collect::<Result<_, _>>()?)
    }

    fn refuse_unless_descended(self, repo: &Repository) -> Result<(), TrunkError> {
        let shared = match repo.merge_base(self.base, self.tip) {
            Ok(shared) => shared,
            Err(none) if none.code() == ErrorCode::NotFound => {
                return Err(TrunkError::new(
                    Code::UnrelatedHistory,
                    "These commits share no history",
                ));
            }
            Err(unreadable) => return Err(unreadable.into()),
        };

        if shared != self.base {
            return Err(TrunkError::new(
                Code::BadRange,
                "Base is not an ancestor of tip",
            ));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests;
