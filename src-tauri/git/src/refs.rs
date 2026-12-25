//! The refs a repository has, as its sidebar lists them: the local branches with what
//! they track, the remote-tracking branches, the tags and the stashes.

mod ahead_behind;

use git2::{Branch, BranchType, Repository};

pub use ahead_behind::AheadBehindMemo;
use ahead_behind::{AheadBehind, Tips};

use crate::commit_id::CommitId;
use crate::error::TrunkError;
use crate::remote_tracking::{Remotes, is_remote_head_alias};
use crate::stash::{self, Stash};

/// Where HEAD points: a branch, which may have no commit yet, or a bare commit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Head {
    Branch(String),
    #[default]
    Detached,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalBranch {
    pub name: String,
    pub is_head: bool,
    /// The remote-tracking branch it tracks, such as `origin/main`.
    pub upstream: Option<String>,
    /// The commit it points at, when it leads to one.
    pub tip: Option<CommitId>,
    /// Commits on the branch and not on its upstream, and the other way round.
    pub ahead: usize,
    pub behind: usize,
    pub last_commit_timestamp: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteTrackingBranch {
    /// The branch's short name, such as `origin/main`.
    pub name: String,
    /// The remote it belongs to, which may itself hold a "/". None when no remote's
    /// fetch refspec writes it, or more than one does.
    pub remote: Option<String>,
    pub tip: Option<CommitId>,
}

impl RemoteTrackingBranch {
    /// The remote it is listed under and its name there. A branch outside its remote's
    /// name, as a fetch into another namespace leaves it, or of no known remote is
    /// listed under its name up to the first "/", and one with no "/" under no remote.
    #[must_use]
    pub fn remote_and_name(&self) -> (Option<&str>, &str) {
        if let Some(remote) = self.remote.as_deref()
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
    /// The tag's full ref name, such as `refs/tags/v1`.
    pub name: String,
    pub short_name: String,
    /// The commit it peels to, when it peels to one.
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

/// Every ref `repo` has.
///
/// A branch that will not read is left out, and one whose upstream or tip will not read is
/// listed without it. `ahead_behind` answers for the branches that have not moved since
/// the listing before.
///
/// # Errors
///
/// Returns the git error when HEAD will not read, or the branches, tags or stashes
/// will not enumerate.
pub fn list(repo: &mut Repository, ahead_behind: &AheadBehindMemo) -> Result<Refs, TrunkError> {
    let checked_out = checked_out(repo)?;
    let local = local_branches(repo, checked_out.as_deref(), ahead_behind)?;
    let remote = remote_tracking_branches(repo)?;
    let tags = tags(repo)?;
    let stashes = stash::list(repo)?;

    Ok(Refs {
        head: head(checked_out.as_deref()),
        local,
        remote,
        tags,
        stashes,
    })
}

/// The full name of the branch HEAD points at, read from its symbolic target so that
/// a branch with no commit yet, as in a new repository, still counts as checked out.
/// None when HEAD is a bare commit.
fn checked_out(repo: &Repository) -> Result<Option<Vec<u8>>, TrunkError> {
    let reference = repo.find_reference("HEAD")?;

    Ok(reference.symbolic_target_bytes().map(<[u8]>::to_vec))
}

fn head(checked_out: Option<&[u8]>) -> Head {
    checked_out
        .and_then(|target| target.strip_prefix(b"refs/heads/"))
        .map_or(Head::Detached, |name| Head::Branch(lossy(name)))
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

/// `branch` as neither ahead of its upstream nor behind it, and the two commits to count
/// between when it has both.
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
        name: branch.name_bytes().map(lossy).unwrap_or_default(),
        is_head: checked_out == Some(branch.get().name_bytes()),
        upstream: upstream.and_then(|upstream| upstream.name_bytes().ok().map(lossy)),
        tip: tip.as_ref().map(|tip| tip.id().into()),
        ahead: 0,
        behind: 0,
        last_commit_timestamp: tip.map_or(0, |tip| tip.author().when().seconds()),
    };

    (listed, tips)
}

/// Every remote-tracking branch but a remote's HEAD, and but a symbolic ref that
/// leads nowhere, named with its remote.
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

/// Every tag, including one that names a tree or a blob, which has no commit to open.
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

/// A ref's name as text, with any bytes that are not UTF-8 replaced, so that the
/// reader still sees which ref it is.
fn lossy(name: &[u8]) -> String {
    String::from_utf8_lossy(name).into_owned()
}

#[cfg(test)]
mod tests;
