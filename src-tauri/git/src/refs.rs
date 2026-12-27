mod ahead_behind;

use git2::{Branch, BranchType, ErrorCode, Repository};

pub use ahead_behind::AheadBehindMemo;
use ahead_behind::{AheadBehind, Tips};

use crate::branch_name::BranchName;
use crate::commit_id::CommitId;
use crate::error::TrunkError;
use crate::remote_name::RemoteName;
use crate::remote_tracking::{Remotes, is_remote_head_alias};
use crate::stash::{self, Stash};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Head {
    Branch(BranchName),
    Detached(CommitId),
    /// Some other ref, such as one that `git symbolic-ref` names.
    #[default]
    OutsideBranches,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalBranch {
    pub name: BranchName,
    pub is_head: bool,
    pub upstream: Option<String>,
    pub tip: Option<CommitId>,
    pub ahead: usize,
    pub behind: usize,
    pub last_commit_timestamp: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteTrackingBranch {
    /// The short name, such as `origin/main`.
    pub name: String,
    /// None when no remote's fetch refspec writes it, or more than one does.
    pub remote: Option<RemoteName>,
    pub tip: Option<CommitId>,
}

impl RemoteTrackingBranch {
    /// A branch outside its remote's name, as a fetch into another namespace leaves it,
    /// or of no known remote is listed under its name up to the first "/", and one with
    /// no "/" under no remote.
    #[must_use]
    pub fn remote_and_name(&self) -> (Option<&str>, &str) {
        if let Some(RemoteName(remote)) = &self.remote
            && let Some(name) = self
                .name
                .strip_prefix(remote)
                .and_then(|rest| rest.strip_prefix('/'))
        {
            return (Some(remote), name);
        }

        match self.name.split_once('/') {
            Some((remote, name)) => (Some(remote), name),
            None => (None, &self.name),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    /// The full name, such as `refs/tags/v1`.
    pub name: String,
    pub short_name: String,
    pub tip: Option<CommitId>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Refs {
    pub head: Head,
    pub local: Vec<LocalBranch>,
    pub remote: Vec<RemoteTrackingBranch>,
    pub tags: Vec<Tag>,
    pub stashes: Vec<Stash>,
}

/// A branch that will not read is left out, and one whose upstream or tip will not read
/// is listed without it.
///
/// # Errors
///
/// Returns the git error when HEAD will not read, or the branches, tags or stashes
/// will not enumerate.
pub fn list(repo: &mut Repository, ahead_behind: &AheadBehindMemo) -> Result<Refs, TrunkError> {
    let CheckedOut { head, ref_name } = checked_out(repo)?;
    let local = local_branches(repo, ref_name.as_deref(), ahead_behind)?;
    let remote = remote_tracking_branches(repo)?;
    let tags = tags(repo)?;
    let stashes = stash::list(repo)?;

    Ok(Refs {
        head,
        local,
        remote,
        tags,
        stashes,
    })
}

/// # Errors
///
/// Returns the git error when the ref is there and will not read.
pub fn exists(repo: &Repository, name: &str) -> Result<bool, TrunkError> {
    match repo.find_reference(name) {
        Ok(_) => Ok(true),
        Err(absent) if absent.code() == ErrorCode::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}

struct CheckedOut {
    head: Head,
    ref_name: Option<Vec<u8>>,
}

/// Read from HEAD's symbolic target, so that a branch with no commit yet, as in a new
/// repository, still counts as checked out.
fn checked_out(repo: &Repository) -> Result<CheckedOut, TrunkError> {
    let reference = repo.find_reference("HEAD")?;
    let ref_name = reference.symbolic_target_bytes().map(<[u8]>::to_vec);
    let branch = ref_name
        .as_deref()
        .and_then(|name| name.strip_prefix(b"refs/heads/"));
    let head = match (branch, reference.target()) {
        (Some(name), _) => Head::Branch(BranchName::listed(name)),
        (None, Some(commit)) => Head::Detached(commit.into()),
        (None, None) => Head::OutsideBranches,
    };

    Ok(CheckedOut { head, ref_name })
}

fn local_branches(
    repo: &Repository,
    checked_out: Option<&[u8]>,
    ahead_behind: &AheadBehindMemo,
) -> Result<Vec<LocalBranch>, TrunkError> {
    let uncounted: Vec<(LocalBranch, Option<Tips>)> = repo
        .branches(Some(BranchType::Local))?
        .filter_map(Result::ok)
        .map(|(branch, _)| uncounted_branch(&branch, checked_out))
        .collect();
    let pairs = uncounted.iter().filter_map(|(_, tips)| *tips).collect();
    let counts = ahead_behind.count(repo, &pairs)?;

    let branches = uncounted
        .into_iter()
        .map(|(branch, tips)| {
            let count = tips.and_then(|tips| counts.get(&tips));
            let AheadBehind { ahead, behind } = count.copied().unwrap_or_default();

            LocalBranch {
                ahead,
                behind,
                ..branch
            }
        })
        .collect();

    Ok(branches)
}

fn uncounted_branch(
    branch: &Branch<'_>,
    checked_out: Option<&[u8]>,
) -> (LocalBranch, Option<Tips>) {
    let upstream = branch.upstream().ok();
    let tip = branch.get().peel_to_commit().ok();
    let tips = tip
        .as_ref()
        .zip(upstream.as_ref())
        .and_then(|(tip, upstream)| {
            Some(Tips {
                branch: tip.id(),
                upstream: upstream.get().target()?,
            })
        });

    let listed = LocalBranch {
        name: BranchName::listed(branch.name_bytes().unwrap_or_default()),
        is_head: checked_out == Some(branch.get().name_bytes()),
        upstream: upstream.and_then(|upstream| upstream.name_bytes().ok().map(lossy)),
        tip: tip.as_ref().map(|tip| tip.id().into()),
        ahead: 0,
        behind: 0,
        last_commit_timestamp: tip.map_or(0, |tip| tip.author().when().seconds()),
    };

    (listed, tips)
}

fn remote_tracking_branches(repo: &Repository) -> Result<Vec<RemoteTrackingBranch>, TrunkError> {
    let remotes = Remotes::read(repo)?;
    let branches = repo
        .branches(Some(BranchType::Remote))?
        .filter_map(Result::ok)
        .filter_map(|(branch, _)| {
            let reference = branch.get();
            let tip = reference.peel_to_commit().ok();
            if reference.symbolic_target_bytes().is_some()
                && (is_remote_head_alias(reference, || &remotes) || tip.is_none())
            {
                return None;
            }

            let name = lossy(branch.name_bytes().ok()?);

            Some(RemoteTrackingBranch {
                name,
                remote: remotes.name_of(&lossy(reference.name_bytes())),
                tip: tip.map(|tip| tip.id().into()),
            })
        })
        .collect();

    Ok(branches)
}

fn tags(repo: &Repository) -> Result<Vec<Tag>, TrunkError> {
    let mut found = Vec::new();
    repo.tag_foreach(|oid, name| {
        found.push((oid, lossy(name)));
        true
    })?;

    let tags = found
        .into_iter()
        .map(|(oid, name)| Tag {
            short_name: name.strip_prefix("refs/tags/").unwrap_or(&name).to_owned(),
            tip: repo
                .find_object(oid, None)
                .and_then(|object| object.peel_to_commit())
                .ok()
                .map(|commit| commit.id().into()),
            name,
        })
        .collect();

    Ok(tags)
}

fn lossy(name: &[u8]) -> String {
    String::from_utf8_lossy(name).into_owned()
}

#[cfg(test)]
mod tests;
