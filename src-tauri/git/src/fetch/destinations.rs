use std::collections::BTreeSet;
use std::path::Path;

use git2::{BranchType, Direction, Repository};

use super::{fetch_error, unsupported};
use crate::error::{Code, TrunkError};
use crate::worktree::branches_used;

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
        collect_held_branches(repo, repo.commondir(), &mut branches)?;
    }
    for name in &repo.worktrees().map_err(fetch_error)? {
        let name = name
            .map_err(fetch_error)?
            .ok_or_else(|| unsupported("worktree name is not UTF-8"))?;
        let admin = repo.commondir().join("worktrees").join(name);
        collect_held_branches(repo, &admin, &mut branches)?;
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

/// Adds the branches the worktree of `admin` uses, which is every local one when what it
/// uses will not read, since it may be any of them.
fn collect_held_branches(
    repo: &Repository,
    admin: &Path,
    held: &mut BTreeSet<String>,
) -> Result<(), TrunkError> {
    let Ok(used) = branches_used(admin) else {
        return collect_local_branches(repo, held);
    };

    held.extend(used.iter().map(|(_, name)| lossy(name)));
    Ok(())
}

fn collect_local_branches(
    repo: &Repository,
    held: &mut BTreeSet<String>,
) -> Result<(), TrunkError> {
    for branch in repo
        .branches(Some(BranchType::Local))
        .map_err(fetch_error)?
    {
        let (branch, _) = branch.map_err(fetch_error)?;
        held.insert(lossy(branch.get().name_bytes()));
    }

    Ok(())
}

fn lossy(name: &[u8]) -> String {
    String::from_utf8_lossy(name).into_owned()
}
