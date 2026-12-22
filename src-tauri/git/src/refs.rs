//! The refs a repository has, as its sidebar lists them: the local branches with what
//! they track, the remote-tracking branches, the tags and the stashes.

use git2::{BranchType, Repository};

use crate::error::TrunkError;
use crate::remote_tracking::{Remotes, is_remote_head_alias};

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
    /// The commit it points at, in hex, when it leads to one.
    pub tip: Option<String>,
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
    pub tip: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    /// The tag's full ref name, such as `refs/tags/v1`.
    pub name: String,
    pub short_name: String,
    /// The commit it peels to, when it peels to one.
    pub tip: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stash {
    pub index: usize,
    pub message: String,
    pub oid: String,
    /// The commit the stash was made on.
    pub parent_oid: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Refs {
    pub head: Head,
    pub local: Vec<LocalBranch>,
    pub remote: Vec<RemoteTrackingBranch>,
    pub tags: Vec<Tag>,
    pub stashes: Vec<Stash>,
}

/// Every ref `repo` has. A branch that will not read is left out, and one whose
/// upstream or tip will not read is listed without it.
///
/// # Errors
///
/// Returns the git error when HEAD will not read, or the branches, tags or stashes
/// will not enumerate.
pub fn list(repo: &mut Repository) -> Result<Refs, TrunkError> {
    let checked_out = checked_out(repo)?;
    let local = local_branches(repo, checked_out.as_deref())?;
    let remote = remote_tracking_branches(repo)?;
    let tags = tags(repo)?;
    let stashes = stashes(repo)?;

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
) -> Result<Vec<LocalBranch>, TrunkError> {
    let branches = repo
        .branches(Some(BranchType::Local))?
        .filter_map(Result::ok)
        .map(|(branch, _)| {
            let name = branch.name_bytes().map(lossy).unwrap_or_default();
            let upstream = branch.upstream().ok();
            let tip = branch.get().peel_to_commit().ok();
            let (ahead, behind) = match (&upstream, &tip) {
                (Some(upstream), Some(tip)) => upstream.get().target().map_or((0, 0), |theirs| {
                    repo.graph_ahead_behind(tip.id(), theirs).unwrap_or((0, 0))
                }),
                _ => (0, 0),
            };

            LocalBranch {
                is_head: checked_out == Some(branch.get().name_bytes()),
                name,
                upstream: upstream.and_then(|upstream| upstream.name_bytes().ok().map(lossy)),
                tip: tip.as_ref().map(|tip| tip.id().to_string()),
                ahead,
                behind,
                last_commit_timestamp: tip.map_or(0, |tip| tip.author().when().seconds()),
            }
        })
        .collect();

    Ok(branches)
}

/// Every remote-tracking branch but a remote's HEAD, and but a symbolic ref that
/// leads nowhere, named with its remote.
fn remote_tracking_branches(repo: &Repository) -> Result<Vec<RemoteTrackingBranch>, TrunkError> {
    let remotes = Remotes::read(repo);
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
                tip: tip.map(|tip| tip.id().to_string()),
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
                .map(|commit| commit.id().to_string()),
            name,
        })
        .collect();

    Ok(tags)
}

/// Every stash, newest first. Reading them needs `repo` mutably, so the commit each
/// was made on is looked up once the walk is over.
fn stashes(repo: &mut Repository) -> Result<Vec<Stash>, TrunkError> {
    let mut found = Vec::new();
    repo.stash_foreach(|index, message, oid| {
        found.push((index, message.to_owned(), *oid));
        true
    })?;

    let stashes = found
        .into_iter()
        .map(|(index, message, oid)| Stash {
            index,
            message,
            oid: oid.to_string(),
            parent_oid: repo
                .find_commit(oid)
                .and_then(|commit| commit.parent_id(0))
                .ok()
                .map(|parent| parent.to_string()),
        })
        .collect();

    Ok(stashes)
}

/// A ref's name as text, with any bytes that are not UTF-8 replaced, so that the
/// reader still sees which ref it is.
fn lossy(name: &[u8]) -> String {
    String::from_utf8_lossy(name).into_owned()
}

#[cfg(test)]
mod tests;
