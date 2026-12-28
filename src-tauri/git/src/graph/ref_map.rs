use git2::{Oid, Reference};

use crate::error::TrunkError;
use crate::graph_layout::{RefLabel, RefType};
use crate::oid_map::OidMap;
use crate::stash::Stash;

/// `head` is compared by name, since other branches may be at its commit too.
///
/// # Errors
///
/// Returns the git error when the repository's refs will not list.
pub(super) fn build_ref_map(
    repo: &git2::Repository,
    head: Option<&Reference<'_>>,
    stashes: &[Stash],
) -> Result<OidMap<Vec<RefLabel>>, TrunkError> {
    let mut map: OidMap<Vec<RefLabel>> = OidMap::default();

    for reference in repo.references()? {
        let reference = reference?;
        if let Some((commit, label)) = branch_or_tag(&reference, head) {
            map.entry(commit).or_default().push(label);
        }
    }

    if let Some(commit) = head
        .filter(|head| !head.is_branch())
        .and_then(Reference::target)
    {
        map.entry(commit).or_default().push(RefLabel {
            name: "HEAD".to_owned(),
            short_name: "HEAD".to_owned(),
            ref_type: RefType::DetachedHead,
            is_head: true,
            color_index: 0,
        });
    }

    for stash in stashes {
        map.entry(stash.oid.oid()).or_default().push(RefLabel {
            name: stash.message.clone(),
            short_name: "stash".to_owned(),
            ref_type: RefType::Stash,
            is_head: false,
            color_index: 0,
        });
    }

    Ok(map)
}

fn branch_or_tag(
    reference: &Reference<'_>,
    head: Option<&Reference<'_>>,
) -> Option<(Oid, RefLabel)> {
    let target = reference.target()?;

    let ref_type = if reference.is_branch() && !reference.is_remote() {
        RefType::LocalBranch
    } else if reference.is_remote() {
        RefType::RemoteBranch
    } else if reference.is_tag() {
        RefType::Tag
    } else {
        return None;
    };

    let commit = if matches!(ref_type, RefType::Tag) {
        reference.peel_to_commit().map_or(target, |c| c.id())
    } else {
        target
    };

    let is_head = matches!(ref_type, RefType::LocalBranch)
        && head.is_some_and(|head| head.name_bytes() == reference.name_bytes());

    let label = RefLabel {
        name: String::from_utf8_lossy(reference.name_bytes()).into_owned(),
        short_name: String::from_utf8_lossy(reference.shorthand_bytes()).into_owned(),
        ref_type,
        is_head,
        color_index: 0,
    };

    Some((commit, label))
}

#[cfg(test)]
mod tests;
