use std::collections::BTreeSet;
use std::path::Path;

use git2::{Direction, Repository};

use super::{fetch_error, unsupported};
use crate::error::{Code, TrunkError};
use crate::worktree::{BranchUse, branches_used};

pub(super) fn reject_checked_out_destinations(
    repo: &Repository,
    remote: &git2::Remote<'_>,
) -> Result<(), TrunkError> {
    if repo.state() != git2::RepositoryState::Clean {
        return Err(TrunkError::new(
            Code::FetchMidOperation,
            "the repository has an unfinished Git operation",
        ));
    }
    let mut branches = BTreeSet::new();
    let common = Repository::open(repo.commondir()).map_err(fetch_error)?;
    if !common.is_bare() {
        collect_held_branches(repo.commondir(), &mut branches);
    }
    for name in &repo.worktrees().map_err(fetch_error)? {
        let name = name
            .map_err(fetch_error)?
            .ok_or_else(|| unsupported("worktree name is not UTF-8"))?;
        let admin = repo.commondir().join("worktrees").join(name);
        collect_held_branches(&admin, &mut branches);
    }
    if remote
        .refspecs()
        .filter(|spec| spec.direction() == Direction::Fetch)
        .any(|spec| branches.iter().any(|branch| spec.dst_matches(branch)))
    {
        return Err(TrunkError::new(
            Code::FetchDestinationCheckedOut,
            "a fetch destination is checked out in this repository or a linked worktree",
        ));
    }
    Ok(())
}

fn collect_held_branches(admin: &Path, branches: &mut BTreeSet<String>) {
    for (how, branch) in branches_used(admin) {
        match how {
            BranchUse::CheckedOut | BranchUse::Rebasing | BranchUse::Bisecting => {
                branches.insert(String::from_utf8_lossy(&branch).into_owned());
            }
            // git fetch refuses this destination too, and Trunk's fetch does not yet.
            BranchUse::MovedByRebase => {}
        }
    }
}
